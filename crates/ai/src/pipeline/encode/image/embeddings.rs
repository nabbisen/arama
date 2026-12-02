use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use anyhow::anyhow;
use arama_cache::{
    CacheConfig, DbLocation, ImageCacheConfig, ImageCacheWriter, LookupResult, UpsertImageRequest,
};
use arama_env::{VIDEO_EXTENSION_ALLOWLIST, cache_storage_path, cache_thumbnail_dir_path};
use arama_sidecar::media::video::video_engine::FfmpegToolchain;

use crate::{
    config::video_similarity_config::VideoSimilarityConfig,
    pipeline::encode::image::{clip, clip_calculator},
    pipeline_manager::video_similarity_pipeline::{VideoPreloadOutcome, VideoSimilarityPipeline},
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmbeddingRunReport {
    pub processed: usize,
    pub skipped: Vec<EmbeddingFileIssue>,
    pub cache_write_failures: Vec<EmbeddingFileIssue>,
}

impl EmbeddingRunReport {
    pub fn has_warnings(&self) -> bool {
        !self.skipped.is_empty() || !self.cache_write_failures.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingFileIssue {
    pub path: PathBuf,
    pub message: String,
}

const NO_USABLE_MODALITY: &str = "failed to initialize any requested embedding modality";
const VIDEO_PIPELINE_UNAVAILABLE: &str = "video pipeline unavailable";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EmbeddingPathAction {
    ProcessImage,
    ProcessVideo,
    SkipVideo,
}

#[derive(Clone, Copy)]
struct EmbeddingAvailability {
    image_calculator: bool,
    video_pipeline: bool,
    video_modality: bool,
}

impl EmbeddingAvailability {
    fn initialization_error(self, paths: &[PathBuf]) -> Option<&'static str> {
        if paths.is_empty() {
            // No work to do is a vacuous success, not a failure: nothing
            // downstream requires a modality we don't have.
            return None;
        }
        let has_image = paths.iter().any(|path| !is_video_path(path));
        let has_video = paths.iter().any(|path| is_video_path(path));
        (!(has_image && self.image_calculator || has_video && self.video_modality))
            .then_some(NO_USABLE_MODALITY)
    }

    fn action_for(self, path: &Path) -> EmbeddingPathAction {
        if !is_video_path(path) {
            EmbeddingPathAction::ProcessImage
        } else if self.video_pipeline {
            EmbeddingPathAction::ProcessVideo
        } else {
            EmbeddingPathAction::SkipVideo
        }
    }
}

/// Task 088: `cancel_flag` is the same flag the thumbnail phase already
/// used (RFC 047 S3.2) - checked here before each file starts, exactly
/// like that phase's own per-chunk check, and threaded into every
/// subprocess a video file's extraction starts, so Stop kills whichever
/// ffmpeg/ffprobe is currently running rather than waiting for the
/// current file to finish.
pub async fn image_embedding(
    paths: Vec<PathBuf>,
    ffmpeg_toolchain: Option<FfmpegToolchain>,
    cancel_flag: Arc<AtomicBool>,
) -> anyhow::Result<EmbeddingRunReport> {
    let has_video = paths.iter().any(|path| is_video_path(path));
    let has_image = paths.iter().any(|path| !is_video_path(path));

    let db_location = DbLocation::Custom(cache_storage_path()?);
    let cache_writer = ImageCacheWriter::as_session(ImageCacheConfig {
        cache_config: CacheConfig {
            db_location,
            read_conns: 4,
            thumbnail_dir: Some(cache_thumbnail_dir_path()?),
        },
    })?;

    let calculator = match clip_calculator() {
        Ok(calculator) => Some(calculator),
        Err(err) if has_image && !has_video => {
            return Err(anyhow!("failed to load clip calculator: {}", err));
        }
        Err(_) => None,
    };

    let video_similarity_config = VideoSimilarityConfig::default();
    let pipeline = ffmpeg_toolchain
        .map(|toolchain| VideoSimilarityPipeline::new(video_similarity_config, toolchain));
    let availability = EmbeddingAvailability {
        image_calculator: calculator.is_some(),
        video_pipeline: pipeline.is_some(),
        video_modality: pipeline
            .as_ref()
            .is_some_and(VideoSimilarityPipeline::has_any_modality),
    };
    if let Some(message) = availability.initialization_error(&paths) {
        return Err(anyhow!(message));
    }

    let mut report = EmbeddingRunReport::default();

    for path in paths {
        // Yield to the async runtime at each file boundary so that
        // Task::abortable() can cancel this loop when the user switches
        // to a different directory before indexing finishes.
        tokio::task::yield_now().await;

        // RFC 047 S3.2's own pattern, explicit here too (Task 088): a
        // chunk/file already dispatched keeps running on its own thread
        // even after this future stops being polled, so this is what
        // actually bounds how much further work can start - not starting
        // the next file is distinct from, and in addition to, the
        // cancellation flag killing whichever subprocess the *current*
        // file's extraction has running right now.
        if cancel_flag.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }

        match availability.action_for(&path) {
            EmbeddingPathAction::SkipVideo => {
                report.skipped.push(EmbeddingFileIssue {
                    path,
                    message: VIDEO_PIPELINE_UNAVAILABLE.to_owned(),
                });
                continue;
            }
            EmbeddingPathAction::ProcessVideo => {
                let Some(pipeline) = &pipeline else {
                    report.skipped.push(EmbeddingFileIssue {
                        path,
                        message: VIDEO_PIPELINE_UNAVAILABLE.to_owned(),
                    });
                    continue;
                };
                let outcome = pipeline.preload(&path, &cancel_flag);
                record_video_outcome(&mut report, path, outcome);
                continue;
            }
            EmbeddingPathAction::ProcessImage => {}
        }

        let Some(calculator) = &calculator else {
            report.skipped.push(EmbeddingFileIssue {
                path,
                message: "image embedding modality unavailable".to_owned(),
            });
            continue;
        };

        match cache_writer.as_reader().lookup(&path) {
            Ok(LookupResult::Hit(x)) if x.features.is_some() => {
                report.processed += 1;
                continue;
            }
            Ok(_) => (),
            Err(err) => {
                report.skipped.push(EmbeddingFileIssue {
                    path,
                    message: err.to_string(),
                });
                continue;
            }
        }

        let embedding = match clip(&path, calculator) {
            Ok(x) => x,
            Err(err) => {
                report.skipped.push(EmbeddingFileIssue {
                    path,
                    message: format!("failed to clip calculation: {err}"),
                });
                continue;
            }
        };
        let req = UpsertImageRequest {
            path: path.clone(),
            // thumbnail_path: path,
            clip_vector: Some(embedding.embedding),
        };
        match cache_writer.upsert(req) {
            Ok(_) => report.processed += 1,
            Err(err) => {
                report.processed += 1;
                report.cache_write_failures.push(EmbeddingFileIssue {
                    path,
                    message: format!("failed to set embedding: {err}"),
                });
            }
        }
    }

    Ok(report)
}

fn is_video_path(path: &Path) -> bool {
    path.extension().is_some_and(|x| {
        VIDEO_EXTENSION_ALLOWLIST.contains(&x.to_string_lossy().to_string().as_str())
    })
}

fn record_video_outcome(
    report: &mut EmbeddingRunReport,
    path: PathBuf,
    outcome: VideoPreloadOutcome,
) {
    match outcome {
        VideoPreloadOutcome::Processed => report.processed += 1,
        VideoPreloadOutcome::Skipped(message) => {
            report.skipped.push(EmbeddingFileIssue { path, message });
        }
        VideoPreloadOutcome::CacheWriteFailed(message) => {
            report.processed += 1;
            report
                .cache_write_failures
                .push(EmbeddingFileIssue { path, message });
        }
        // RFC 047 S7: a cancelled file is not a failed file - it is left
        // out of every count here, which is exactly what makes the next
        // run index it again (nothing was cached for it; see Task 088's
        // own evidence).
        VideoPreloadOutcome::Cancelled => {}
    }
}

#[cfg(test)]
mod tests;
