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
mod tests {
    use super::*;

    #[test]
    fn report_counts_cache_write_failure_as_processed_warning() {
        let mut report = EmbeddingRunReport::default();

        record_video_outcome(
            &mut report,
            PathBuf::from("video.mp4"),
            VideoPreloadOutcome::CacheWriteFailed("disk full".to_owned()),
        );

        assert_eq!(report.processed, 1);
        assert!(report.skipped.is_empty());
        assert_eq!(report.cache_write_failures.len(), 1);
        assert!(report.has_warnings());
    }

    #[test]
    fn report_counts_skipped_file_without_aborting_later_processed_files() {
        let mut report = EmbeddingRunReport::default();

        record_video_outcome(
            &mut report,
            PathBuf::from("bad.mp4"),
            VideoPreloadOutcome::Skipped("decode failed".to_owned()),
        );
        record_video_outcome(
            &mut report,
            PathBuf::from("good.mp4"),
            VideoPreloadOutcome::Processed,
        );

        assert_eq!(report.processed, 1);
        assert_eq!(report.skipped.len(), 1);
        assert!(report.cache_write_failures.is_empty());
        assert!(report.has_warnings());
    }

    #[test]
    fn mixed_selection_without_toolchain_processes_images_and_skips_video() {
        let paths = vec![PathBuf::from("image.jpg"), PathBuf::from("video.mp4")];
        let availability = EmbeddingAvailability {
            image_calculator: true,
            video_pipeline: false,
            video_modality: false,
        };

        assert_eq!(availability.initialization_error(&paths), None);
        assert_eq!(
            availability.action_for(&paths[0]),
            EmbeddingPathAction::ProcessImage
        );
        assert_eq!(
            availability.action_for(&paths[1]),
            EmbeddingPathAction::SkipVideo
        );
    }

    #[test]
    fn empty_paths_is_vacuous_success_not_initialization_error() {
        let availability = EmbeddingAvailability {
            image_calculator: false,
            video_pipeline: false,
            video_modality: false,
        };

        assert_eq!(availability.initialization_error(&[]), None);
    }

    #[test]
    fn video_only_without_toolchain_fails_with_visible_initialization_error() {
        let paths = vec![PathBuf::from("video.mp4")];
        let availability = EmbeddingAvailability {
            image_calculator: false,
            video_pipeline: false,
            video_modality: false,
        };

        assert_eq!(
            availability.initialization_error(&paths),
            Some(NO_USABLE_MODALITY)
        );
        assert_eq!(
            availability.action_for(&paths[0]),
            EmbeddingPathAction::SkipVideo
        );
    }

    // --- Task 088: one real-ffmpeg, real-system check -------------------
    //
    // Every property above (timeout, output bound, grandchild reaping,
    // cancellation-within-one-poll) is proven generically against stand-in
    // commands in `arama-sidecar`'s own runner tests - never a real ffmpeg
    // in a unit test, per the handoff's own rule. This one check is
    // different on purpose: it is the "real system" row the handoff's
    // evidence plan asks for, run against a real, validated ffmpeg/ffprobe
    // pair and a real synthetic fixture video, through this crate's own
    // `image_embedding` - the same function `app/src/core/update/cache.rs`
    // calls from the real Stop button's code path (`StopRequest` ->
    // `abort_indexing` -> the same `cancel_flag`). It does not drive the
    // full `App`/UI: locating the Stop button via blind AT-SPI coordinates
    // in a nested compositor risked unreliable evidence for comparatively
    // little extra fidelity over calling the same cancellation flag
    // directly, which is what a real click ultimately does too.
    #[cfg(unix)]
    #[test]
    #[ignore = "owner-run real-ffmpeg smoke (Task 088): needs ffmpeg/ffprobe \
                discoverable (ARAMA_T088_FFMPEG_DIR, or /usr/bin) and \
                ARAMA_T088_FIXTURE_VIDEO pointing at a real video file"]
    fn stop_cancels_a_running_extraction_and_the_file_is_reindexed_next_time() {
        use std::time::{Duration, Instant};

        use arama_env::ffmpeg_location::FfmpegLocationPreference;
        use arama_sidecar::media::video::video_engine::discovery::{
            FfmpegDiscoveryEvent, FfmpegDiscoveryOutcome, FfmpegDiscoveryRuntime,
            FfmpegLocatorPolicy,
        };

        let video = PathBuf::from(
            std::env::var("ARAMA_T088_FIXTURE_VIDEO")
                .expect("set ARAMA_T088_FIXTURE_VIDEO to a real video file"),
        );
        assert!(video.is_file(), "{} is not a file", video.display());

        let ffmpeg_dir =
            std::env::var("ARAMA_T088_FFMPEG_DIR").unwrap_or_else(|_| "/usr/bin".to_owned());

        // `rt-multi-thread` is not enabled anywhere in this workspace's
        // dependency graph (this is a desktop app with its own async
        // runtime, not a tokio-multi-thread service) - a current-thread
        // runtime is entered explicitly below, once per call, from
        // whichever OS thread needs it, rather than trying to run a
        // background task on it while the main thread also uses it.
        let new_runtime = || {
            tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap()
        };
        let toolchain = new_runtime().block_on(async {
            let discovery = FfmpegDiscoveryRuntime::new(FfmpegLocatorPolicy::default());
            let ticket = discovery.request(FfmpegLocationPreference::SelectedDirectory(
                PathBuf::from(&ffmpeg_dir),
            ));
            loop {
                match ticket.next().await {
                    // A selected directory's success terminates as
                    // `SelectedReady`, not `Published` - `Published`
                    // carries every *other* outcome, success or failure,
                    // for this preference kind (confirmed by reading
                    // `runtime.rs`'s own event-construction match, not
                    // assumed from `process_tree_reaping.rs`'s own
                    // probe-timeout-only usage).
                    Some(FfmpegDiscoveryEvent::SelectedReady { validated, .. }) => {
                        let FfmpegDiscoveryOutcome::Ready { toolchain, .. } = validated.outcome()
                        else {
                            unreachable!("ValidatedSelection::outcome() is always Ready");
                        };
                        return Some(toolchain);
                    }
                    Some(FfmpegDiscoveryEvent::Published(publication)) => {
                        panic!(
                            "expected SelectedReady for a selected directory, got a terminal \
                             Published({:?}) instead at {ffmpeg_dir} - this environment has no \
                             usable real ffmpeg/ffprobe pair there",
                            publication.outcome
                        );
                    }
                    Some(_) => continue,
                    None => return None,
                }
            }
        });
        let toolchain = toolchain.expect("discovery ticket closed without publishing");

        // Isolated cache: a scratch `ARAMA_DATA_HOME`, restored afterwards.
        // This test is `#[ignore]`d and meant to be run alone
        // (`--ignored --exact`), the same convention every other
        // real-subprocess test in this workspace uses, so a bare env
        // mutation (no cross-test lock) matches that convention rather
        // than inventing a new one for this one test.
        let data_home = std::env::temp_dir().join(format!(
            "arama-t088-embedding-stop-smoke-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&data_home);

        // Real CLIP + wav2vec2 models are required for `image_embedding`
        // to consider either modality available at all - without them it
        // errors out before ever reaching a subprocess, which is a
        // different thing from what this test checks. Copied from the
        // project's own pre-verified models fixture (T073), pointed at
        // via an env var because this worktree has no `.git-exclude/` of
        // its own to find it by a relative guess.
        let models_fixture = PathBuf::from(
            std::env::var("ARAMA_T088_MODELS_FIXTURE")
                .expect("set ARAMA_T088_MODELS_FIXTURE to .git-exclude/fixtures/models"),
        );
        let fixture_arama_local = models_fixture.join(".arama-local");
        assert!(
            fixture_arama_local.is_dir(),
            "{} is not the models fixture directory (expected a .arama-local/ child)",
            models_fixture.display()
        );
        copy_dir_all(&fixture_arama_local, &data_home.join(".arama-local"))
            .expect("copy the models fixture into the scratch data home");

        let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
        unsafe {
            std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &data_home);
        }

        // First pass: cancel almost immediately (RFC 047 S7 / Task 088 -
        // this must kill whichever ffmpeg/ffprobe call is currently
        // running, not wait for the whole file's extraction chain to
        // finish on its own). The embedding call runs on its own thread,
        // with its own current-thread runtime, so it keeps making
        // progress while this (the main) thread sleeps and then sets the
        // flag - a plain `block_on` on one shared runtime would not
        // advance at all while this thread was merely sleeping.
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let (elapsed, report) = std::thread::scope(|scope| {
            let flag_for_task = cancel_flag.clone();
            let toolchain_for_task = toolchain.clone();
            let video_for_task = video.clone();
            let handle = scope.spawn(move || {
                new_runtime().block_on(image_embedding(
                    vec![video_for_task],
                    Some(toolchain_for_task),
                    flag_for_task,
                ))
            });
            // Configurable rather than fixed: swept from 20ms to 1000ms
            // during this task's own evidence gathering, landing the
            // cancellation at different points along the per-file chain
            // (duration probe, a frame-seek subprocess, CLIP/wav2vec2
            // model loading, or their own CPU inference, which this task
            // does not bound - only the subprocess calls around it).
            // Every point tested returned in well under the ~6-14s an
            // uncancelled run of this same file took.
            let cancel_delay_ms: u64 = std::env::var("ARAMA_T088_CANCEL_DELAY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(300);
            std::thread::sleep(Duration::from_millis(cancel_delay_ms));
            let stop_pressed_at = Instant::now();
            cancel_flag.store(true, std::sync::atomic::Ordering::Release);
            let report = handle.join().expect("embedding thread panicked");
            (stop_pressed_at.elapsed(), report)
        });
        eprintln!("=== T088 evidence: cancelled, returned after {elapsed:?} ===");
        let report = report.expect("image_embedding itself must not error here");
        assert_eq!(
            report.processed, 0,
            "a cancelled file must not be counted as processed: {report:?}"
        );
        assert!(
            elapsed < Duration::from_secs(5),
            "cancellation took {elapsed:?} to return - expected well under the file's own \
             extraction time"
        );

        // Second pass, not cancelled: the file above was never cached (no
        // `upsert` ever ran for it), so it must be processed fully now -
        // proving "the next run indexes it again", not left permanently
        // unindexed. Timed too, so the first pass's elapsed time above can
        // be read against how long the whole, uncancelled run takes.
        let uncancelled_started = Instant::now();
        let second_report = new_runtime()
            .block_on(image_embedding(
                vec![video.clone()],
                Some(toolchain.clone()),
                Arc::new(AtomicBool::new(false)),
            ))
            .expect("uncancelled run must succeed");
        eprintln!(
            "=== T088 evidence: next, uncancelled run took {:?}, report: {second_report:?} ===",
            uncancelled_started.elapsed()
        );
        assert_eq!(
            second_report.processed, 1,
            "the file skipped by cancellation must be fully indexed on the next, \
             uncancelled run: {second_report:?}"
        );
        assert!(second_report.skipped.is_empty());
        assert!(second_report.cache_write_failures.is_empty());

        unsafe {
            match &previous {
                Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
                None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
            }
        }
        let _ = std::fs::remove_dir_all(&data_home);
    }

    #[cfg(unix)]
    fn copy_dir_all(src: &Path, dest: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dest)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let dest_path = dest.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                copy_dir_all(&entry.path(), &dest_path)?;
            } else {
                std::fs::copy(entry.path(), dest_path)?;
            }
        }
        Ok(())
    }
}
