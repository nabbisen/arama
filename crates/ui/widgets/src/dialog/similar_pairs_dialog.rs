use std::path::PathBuf;
use std::sync::Arc;

use arama_ai::{
    config::video_similarity_config::VideoSimilarityConfig,
    pipeline::score::similarity::{
        image::{SimilarImagePair, find_similar_pairs, sort_pairs},
        scan_control::ScanControl,
        video::video_similarity_calculator::score_mean_vectors,
    },
};
use arama_cache::{
    CacheConfig, DbLocation, ImageCacheConfig, ImageCacheReader, LookupResult, VideoCacheConfig,
    VideoCacheReader,
};
use arama_env::{
    IMAGE_EXTENSION_ALLOWLIST, VIDEO_EXTENSION_ALLOWLIST, cache_storage_path,
    cache_thumbnail_dir_path,
};
use arama_sidecar::media::video::video_engine::FfmpegToolchain;
use iced::Task;
use rayon::prelude::*;
use swdir::DirNode;

use crate::media_preview::{self, Fit, PreviewStore};

#[cfg(test)]
mod draws_without_panicking_on_tiny_skia;
pub mod message;
mod remeasure;
mod types;
mod update;
mod view;

use types::SimilarPair;

/// T110 (handoff §6.4, R9): "each dialog's list (strip, pairs): 64
/// MiB... dropped with the dialog" - the same budget `MediaFocusDialog`
/// gives its own strip.
const PAIRS_PREVIEW_BUDGET_BYTES: u64 = 64 * 1024 * 1024;

/// T110 (handoff §6.4, R9): one row's own vertical extent in `view.rs`'s
/// list - a fixed-height `similarity_badge` (`20`, see that module's own
/// `.height(20)`) stacked with no spacing above `MAX_THUMBNAIL_SIZE`'s
/// own two side-by-side thumbnails, plus the list's own
/// `column![].spacing(10)` gap to the next row - the one place both
/// this and the real layout (`view.rs`) read from (handoff §10).
const PAIR_ROW_VERTICAL_EXTENT: f32 = arama_env::MAX_THUMBNAIL_SIZE as f32 + 20.0 + 10.0;

// Review 162: re-exported (not just `pub` inside a private `types` module)
// so `app`'s own tests can construct a payload for `Message::EmbeddingsReady`
// without widening anything else - `types` stays private, only this one
// type, already shaped for exactly this (public fields, a hand-written
// `Default`), becomes nameable from outside this crate.
pub use crate::dialog::similar_pairs_dialog::types::EmbeddingsReadyResult;
use crate::dialog::similar_pairs_dialog::types::SimilarPairItem;
use crate::dialog::similarity_read_outcome::SimilarityReadOutcome;

/// RFC 047 S3.3: one cap applied to the merged image-and-video list, not
/// one cap per media type. Images alone used to be capped here at 50
/// while videos had no cap at all - an asymmetry nobody chose, just what
/// happens when a bound is added to one path and not the other.
const MAX_SIMILAR_PAIRS: usize = 50;

#[derive(Clone, Debug)]
pub struct SimilarPairsDialog {
    dir_node: DirNode,
    pairs: Option<Vec<SimilarPair>>,
    /// How many pairs matched the threshold before `MAX_SIMILAR_PAIRS`
    /// was applied (RFC 047 S3.3). Equal to `pairs.len()` whenever
    /// nothing was truncated; the dialog only mentions a cap when the
    /// two differ, so a reader is never told "showing 50 of 50".
    total_found: usize,
    /// Set when any cache read failed while preparing `pairs` (RFC 035).
    /// One aggregated flag per dialog open, not one per failed file.
    has_read_error: bool,
    /// RFC 036: distinguishes "nothing indexed yet" from "searched and
    /// found nothing" when `pairs` is empty and there was no read error.
    nothing_indexed: bool,
    /// RFC 036: true when the directory has video paths but no
    /// ffmpeg/ffprobe pair was found, so video comparison did not run.
    ffmpeg_missing_with_videos: bool,
    hovered_media_item_path_str: Option<String>,
    similarity_threshold: f32,
    ffmpeg_toolchain: Option<FfmpegToolchain>,
    /// RFC 047 S6 / review 161 #3: `(compared, total)` as of the last
    /// `Message::Progress` tick. `(0, 0)` before scoring starts (the
    /// cache-read phase has nothing to report yet) and while `pairs` is
    /// already `Some` (nothing left to report).
    scan_progress: (usize, usize),
    /// T087 (RFC 054 §3.5, handoff §6.4): which pair is current - the
    /// list's one roving Tab stop. `None` while scanning or when the
    /// result is empty (focus stays on Close in both cases); `Some(0)`
    /// as soon as a non-empty result arrives.
    current_pair_index: Option<usize>,
    /// T110 (handoff §6.4, §6.5, R9): this dialog's own preview store -
    /// `view.rs` draws each pair's two images with
    /// `media_preview::view::compact` instead of a `Handle::from_path`.
    preview_store: PreviewStore,
    /// T110 (handoff §6.4, R9): the list's own scrollable viewport, as
    /// of the last real `on_scroll` (`Message::Scrolled`) - `None`
    /// before the first scroll, same reasoning as the gallery's and the
    /// strip's own `last_viewport` fields.
    last_viewport: Option<media_preview::Viewport>,
    /// T110 (handoff §6.1, R9): the window's scale factor, read once
    /// when this dialog opens - same known gap as `MediaFocusDialog`'s
    /// own field of the same name (see that struct's doc comment on
    /// it): a rescale while this dialog is already open does not
    /// re-request anything at a new physical size until the next
    /// scroll or fetch.
    window_scale_factor: f32,
}

#[derive(Clone)]
struct VideoEmbedding {
    path: String,
    thumbnail_path: Option<String>,
    clip_vector: Option<Vec<f32>>,
    audio_vector: Option<Vec<f32>>,
}

impl SimilarPairsDialog {
    /// T086 (RFC 054 §3.3): Close is this dialog's own focus-on-open target.
    pub const CLOSE_BUTTON_ID: &'static str = "similar-pairs-dialog-close-button";
    /// T087 (RFC 054 §3.5, handoff §6.4): the list's one roving Tab stop.
    pub const CURRENT_PAIR_ID: &'static str = "similar-pairs-dialog-current-pair";
    /// T104 R1 rework (review 205): every row's score badge, current or
    /// not, carries this id on the fixed-width `container` that wraps
    /// it - so a test can find and measure every row's rendered width
    /// directly and confirm they are all equal. Not a Tab stop; shared
    /// across every row on purpose (the same id marks "a score badge",
    /// not one specific widget), the same way `view/tests.rs`'s own
    /// `Inventory` already reads `container` bounds by id for `Close`.
    pub const SCORE_BADGE_ID: &'static str = "similar-pairs-dialog-score-badge";
    /// T110 (review 209 round 3, R12/R13): this list's own scrollable -
    /// previously unidentified, so nothing could ever ask it for its
    /// real on-screen bounds (`remeasure::task`'s own doc comment
    /// explains why that question has to be askable at all).
    pub const SCROLLABLE_ID: &'static str = "similar-pairs-dialog-scrollable";

    pub fn new<T: Into<DirNode>>(
        dir_node: T,
        pairs: Option<Vec<SimilarPair>>,
        similarity_threshold: f32,
        ffmpeg_toolchain: Option<FfmpegToolchain>,
        window_scale_factor: f32,
    ) -> Self {
        let total_found = pairs.as_ref().map_or(0, Vec::len);
        let current_pair_index = pairs.as_ref().and_then(|p| (!p.is_empty()).then_some(0));
        Self {
            dir_node: dir_node.into(),
            pairs,
            total_found,
            has_read_error: false,
            nothing_indexed: false,
            ffmpeg_missing_with_videos: false,
            hovered_media_item_path_str: None,
            similarity_threshold,
            ffmpeg_toolchain,
            scan_progress: (0, 0),
            current_pair_index,
            preview_store: PreviewStore::new(PAIRS_PREVIEW_BUDGET_BYTES),
            last_viewport: None,
            window_scale_factor,
        }
    }

    /// T110 (handoff §6.4, §6.5, R9): the strip's own "thumbnail, else
    /// original" choice (`MediaFocusDialog::strip_decode_path`), applied
    /// to both sides of one pair.
    fn pair_decode_paths(pair: &SimilarPair) -> [PathBuf; 2] {
        [
            PathBuf::from(
                pair.left
                    .thumbnail_path
                    .as_deref()
                    .unwrap_or(&pair.left.path),
            ),
            PathBuf::from(
                pair.right
                    .thumbnail_path
                    .as_deref()
                    .unwrap_or(&pair.right.path),
            ),
        ]
    }

    /// T110 (handoff §6.4, R9): asks `self.preview_store` for both
    /// images of every pair on screen right now plus the margin either
    /// side (`self.last_viewport`), and for the current pair's two
    /// images even if it falls outside that - the same "a programmatic
    /// scroll... counts too" reasoning as the gallery's and the strip's
    /// own equivalents. Shared by a real scroll (`Message::Scrolled`), a
    /// keyboard move (`Message::Move`), a fresh scan
    /// (`Message::EmbeddingsReady`) and opening a pair
    /// (`Message::SelectCurrentPair`).
    fn request_pair_previews(&mut self) -> Task<message::Message> {
        let Some(pairs) = &self.pairs else {
            return Task::none();
        };
        if pairs.is_empty() {
            return Task::none();
        }
        let total_items = pairs.len();

        let (visible_range, wanted_range) = match self.last_viewport {
            Some(viewport) => (
                media_preview::visible_item_range(
                    viewport,
                    PAIR_ROW_VERTICAL_EXTENT,
                    1,
                    total_items,
                ),
                media_preview::wanted_item_range(
                    viewport,
                    PAIR_ROW_VERTICAL_EXTENT,
                    1,
                    total_items,
                ),
            ),
            None => (0..0, 0..0),
        };

        let paths_at = |index: usize| Self::pair_decode_paths(&pairs[index]);

        let mut visible_paths: Vec<PathBuf> = visible_range.clone().flat_map(paths_at).collect();
        let mut margin_paths: Vec<PathBuf> = Vec::new();
        for index in (wanted_range.start..visible_range.start).rev() {
            margin_paths.extend(paths_at(index));
        }
        for index in visible_range.end..wanted_range.end {
            margin_paths.extend(paths_at(index));
        }

        if let Some(current) = self.current_pair_index {
            for path in paths_at(current.min(total_items - 1)) {
                if !visible_paths.contains(&path) {
                    visible_paths.push(path);
                }
            }
        }

        let side_px = media_preview::side_px(
            arama_env::MAX_THUMBNAIL_SIZE as u32,
            self.window_scale_factor,
        );
        self.preview_store.sync_wanted(
            &visible_paths,
            &margin_paths,
            Fit::Cover { side_px },
            message::Message::PreviewResult,
        )
    }

    /// T110 (review 209 round 3, R13): call after anything app-level
    /// that may have changed what this list should show without this
    /// dialog's own `update` ever running for it - a window resize or
    /// a rescale (`app/src/core/update.rs`'s own handlers for both).
    /// `message::Message::Remeasured`'s handler is what actually asks
    /// this list's own `PreviewStore` again, once this `Task` resolves.
    pub fn refresh_visible(&self) -> Task<message::Message> {
        remeasure::task()
    }

    /// T087 (handoff §6.4): the current pair's left path, for Enter to
    /// open - `None` while there is no current pair.
    pub fn current_pair_left_path(&self) -> Option<String> {
        let pairs = self.pairs.as_ref()?;
        let index = self.current_pair_index?;
        pairs.get(index).map(|pair| pair.left.path.clone())
    }

    /// Current `(compared, total)` - for the caller's subscription to
    /// read against the live `ScanControl` it is holding; this method
    /// has nothing to do with that polling itself, it is just a typed
    /// accessor for `view()`/`update()`'s own stored copy.
    pub fn scan_progress(&self) -> (usize, usize) {
        self.scan_progress
    }

    /// `true` until `Message::EmbeddingsReady` has set `pairs`. Review
    /// 162's test needs this from `app` (a separate crate) to assert a
    /// stale, dropped result left the dialog untouched - everything else
    /// about `pairs` stays private.
    pub fn is_scanning(&self) -> bool {
        self.pairs.is_none()
    }

    /// RFC 047 S3.3/S6, review 161 #2/#3: the scan must be interruptible
    /// *and* report a determinate count, not only that it is running.
    ///
    /// **Why `Task::abortable()` cannot provide the cancellation**:
    /// `prepare_embeddings` is synchronous, CPU-heavy (O(N^2)) work with
    /// no await point of its own, run inside `tokio::task::spawn_blocking`
    /// so this `Task` has an await point at all - but aborting a
    /// `spawn_blocking` task has **no effect on the blocking closure
    /// itself** (`tokio-1.54.1/src/task/blocking.rs:106-110`: *"If you
    /// call abort on a spawn_blocking task, then this will not have any
    /// effect, and the task will continue running normally."*). So
    /// cancellation here uses the same mechanism as
    /// `run_thumbnail_phase`'s chunk loop: a flag the work itself checks
    /// from the inside, not a `Task`-level drop. `ScanControl` carries
    /// that flag and the progress counters `find_similar_pairs` and
    /// `find_similar_video_pairs` advance once per outer row.
    ///
    /// Returns the `Arc<ScanControl>` alongside the `Task` because this
    /// method only has `&self`, not a place on `App` to store it - the
    /// caller (the dialog-open handler) keeps it to cancel on dialog
    /// close and to poll for progress.
    ///
    /// `generation` (review 162) is the caller's own scan counter,
    /// incremented and captured at the moment this scan starts - carried
    /// through unchanged to the result's `Message::EmbeddingsReady(generation,
    /// _)`, so the caller can tell a result produced by *this* call apart
    /// from one left over by an earlier, unabortable scan that is still
    /// running when this one starts.
    pub fn default_task(&self, generation: u64) -> (Task<message::Message>, Arc<ScanControl>) {
        let dir_node = self.dir_node.clone();
        let threshold = self.similarity_threshold;
        let ffmpeg_toolchain = self.ffmpeg_toolchain.clone();
        let control = Arc::new(ScanControl::new());
        let task_control = control.clone();
        let task = Task::perform(
            async move {
                let control = task_control;
                tokio::task::spawn_blocking(move || {
                    prepare_embeddings(dir_node, threshold, ffmpeg_toolchain, &control)
                })
                .await
                .unwrap_or_default()
            },
            move |result| message::Message::EmbeddingsReady(generation, result),
        );
        (task, control)
    }
}

/// Synchronous, deliberately: every call inside it (cache reads, the
/// O(N^2) scorers) is synchronous already, and `default_task` is what
/// gives this a `spawn_blocking`/await point for cancellation - adding
/// an `async fn` here with no `.await` inside it would just recreate the
/// shape RFC 047 is about (see `handle_cache_require`'s own history).
fn prepare_embeddings(
    dir_node: DirNode,
    similarity_threshold: f32,
    ffmpeg_toolchain: Option<FfmpegToolchain>,
    control: &ScanControl,
) -> EmbeddingsReadyResult {
    let paths = dir_node.flatten_paths();

    // RFC 035: every cache-read failure below sets `had_errors` rather than
    // discarding what was already collected. An empty cache is not a
    // failure — this stays `false` unless a read actually fails.
    let mut had_errors = false;

    let db_location = match cache_storage_path() {
        Ok(path) => DbLocation::Custom(path),
        Err(err) => {
            eprintln!("failed to get cache storage path: {err}");
            return EmbeddingsReadyResult {
                outcome: SimilarityReadOutcome {
                    items: vec![],
                    had_errors: true,
                    nothing_indexed: false,
                    ffmpeg_missing_with_videos: false,
                },
                total_found: 0,
            };
        }
    };
    let read_conns = 4;
    let thumbnail_dir = match cache_thumbnail_dir_path() {
        Ok(path) => Some(path),
        Err(err) => {
            eprintln!("failed to get cache thumbnail dir path: {err}");
            return EmbeddingsReadyResult {
                outcome: SimilarityReadOutcome {
                    items: vec![],
                    had_errors: true,
                    nothing_indexed: false,
                    ffmpeg_missing_with_videos: false,
                },
                total_found: 0,
            };
        }
    };
    let cache_config = CacheConfig {
        db_location,
        read_conns,
        thumbnail_dir,
    };

    let mut image_path_embeddings: Vec<(String, Option<String>, Vec<f32>)> = vec![];
    let image_paths: Vec<&PathBuf> = paths
        .iter()
        .filter(|x| {
            x.extension().is_some_and(|x| {
                IMAGE_EXTENSION_ALLOWLIST.contains(&x.to_string_lossy().to_string().as_str())
            })
        })
        .collect();
    if !image_paths.is_empty() {
        let image_cache_reader = ImageCacheReader::as_session(ImageCacheConfig {
            cache_config: cache_config.clone(),
        });
        match image_cache_reader {
            Ok(image_cache_reader) => {
                for path in &image_paths {
                    let lookup = match image_cache_reader.lookup(path) {
                        Ok(lookup) => lookup,
                        Err(err) => {
                            eprintln!("failed to lookup image cache entry: {err}");
                            had_errors = true;
                            continue;
                        }
                    };
                    let feature = match lookup {
                        LookupResult::Hit(x) => x
                            .features
                            .map(|f| (x.path, x.thumbnail_path, f.clip_vector)),
                        _ => None,
                    };

                    if let Some(feature) = feature {
                        image_path_embeddings.push(feature);
                    }
                }
            }
            Err(err) => {
                eprintln!("failed to get image cache reader: {err}");
                had_errors = true;
            }
        }
    }

    let mut video_path_embeddings: Vec<VideoEmbedding> = vec![];
    let video_paths: Vec<&PathBuf> = paths
        .iter()
        .filter(|x| {
            x.extension().is_some_and(|x| {
                VIDEO_EXTENSION_ALLOWLIST.contains(&x.to_string_lossy().to_string().as_str())
            })
        })
        .collect();
    // RFC 036: captured before `ffmpeg_toolchain` is moved into the match
    // below. `is_none()` borrows, so this doesn't consume it early.
    let ffmpeg_missing_with_videos = !video_paths.is_empty() && ffmpeg_toolchain.is_none();
    if !video_paths.is_empty() {
        match ffmpeg_toolchain {
            Some(toolchain) => {
                let video_cache_reader = VideoCacheReader::as_session(VideoCacheConfig {
                    cache_config,
                    ffmpeg_path: Some(toolchain.ffmpeg_path().to_path_buf()),
                });
                match video_cache_reader {
                    Ok(video_cache_reader) => {
                        for path in &video_paths {
                            let lookup = match video_cache_reader.lookup(path) {
                                Ok(lookup) => lookup,
                                Err(err) => {
                                    eprintln!("failed to lookup video cache entry: {err}");
                                    had_errors = true;
                                    continue;
                                }
                            };
                            let feature = match lookup {
                                LookupResult::Hit(x) => x.features.map(|f| VideoEmbedding {
                                    path: x.path,
                                    thumbnail_path: x.thumbnail_path,
                                    clip_vector: f.clip_vector,
                                    audio_vector: f.wav2vec2_vector,
                                }),
                                _ => None,
                            };

                            if let Some(feature) = feature {
                                video_path_embeddings.push(feature);
                            }
                        }
                    }
                    Err(err) => {
                        eprintln!("failed to get video cache reader: {err}");
                        had_errors = true;
                    }
                }
            }
            None => {
                eprintln!("failed to discover a compatible ffmpeg/ffprobe pair");
                // Deliberately excluded from `had_errors` (RFC 035 §3.1):
                // video comparison never ran, so nothing failed to be read.
                // Missing ffmpeg has its own dedicated, actionable surface
                // (Settings -> AI's `settings.ai.ffmpeg_*` states) rather
                // than this dialog's generic read-failure message.
            }
        }
    }

    // RFC 036: distinguishes "nothing indexed yet" from "searched and
    // found nothing" when the final `items` list is empty. Computed from
    // what was actually collected, independent of *why* video embeddings
    // may be empty (skipped for missing ffmpeg, or genuinely unindexed) -
    // `ffmpeg_missing_with_videos` carries that distinction separately.
    let nothing_indexed = image_path_embeddings.is_empty() && video_path_embeddings.is_empty();

    // RFC 047 S6 / review 161 #3: the total is known once the cache
    // reads above finish, before scoring starts - set it here so a
    // progress tick during the very first row already has a real
    // denominator rather than 0.
    control.set_total(image_path_embeddings.len() + video_path_embeddings.len());

    // RFC 047 S3.3: images and videos are scored separately (different
    // feature spaces) but share one cap, applied once on the merged,
    // globally re-sorted list - never one cap per media type. Both
    // `find_similar_pairs` and `find_similar_video_pairs` are already
    // uncapped and individually sorted; merging two individually-sorted
    // lists still needs a full re-sort, since the merge is by
    // concatenation, not by score. Both also share `control`: its
    // `compared` count advances across images first, then videos, so
    // the dialog can report one running "N of M" across the whole scan
    // rather than two.
    let mut similar_pairs =
        find_similar_pairs(&image_path_embeddings, similarity_threshold, control);
    let video_pairs =
        find_similar_video_pairs(&video_path_embeddings, similarity_threshold, control);
    similar_pairs.extend(video_pairs);
    sort_pairs(&mut similar_pairs);
    let total_found = similar_pairs.len();
    similar_pairs.truncate(MAX_SIMILAR_PAIRS);

    let items = similar_pairs
        .into_iter()
        .map(
            |((left_path, left_thumbnail_path), (right_path, right_thumbnail_path), similarity)| {
                SimilarPair {
                    left: SimilarPairItem {
                        path: left_path,
                        thumbnail_path: left_thumbnail_path,
                    },
                    right: SimilarPairItem {
                        path: right_path,
                        thumbnail_path: right_thumbnail_path,
                    },
                    similarity,
                }
            },
        )
        .collect();
    EmbeddingsReadyResult {
        outcome: SimilarityReadOutcome {
            items,
            had_errors,
            nothing_indexed,
            ffmpeg_missing_with_videos,
        },
        total_found,
    }
}

/// Same cancellation/progress contract as `find_similar_pairs`
/// (review 161 #2/#3): `control` checked once per outer row, before its
/// O(n) inner loop, and advanced once per row actually scored. Continues
/// `control`'s running count rather than starting its own, so a scan
/// spanning images then videos reports one coherent "N of M".
fn find_similar_video_pairs(
    map: &[VideoEmbedding],
    threshold: f32,
    control: &ScanControl,
) -> Vec<SimilarImagePair> {
    let config = VideoSimilarityConfig::default();
    let mut pairs = (0..map.len())
        .into_par_iter()
        .flat_map(|i| {
            if control.is_cancelled() {
                return Vec::new();
            }
            let left = &map[i];
            let mut pairs = Vec::new();
            for right in map.iter().skip(i + 1) {
                let Some(score) = score_mean_vectors(
                    left.clip_vector.as_deref(),
                    left.audio_vector.as_deref(),
                    right.clip_vector.as_deref(),
                    right.audio_vector.as_deref(),
                    config.image_weight,
                    config.audio_weight,
                ) else {
                    continue;
                };
                if threshold <= score {
                    pairs.push((
                        (left.path.clone(), left.thumbnail_path.clone()),
                        (right.path.clone(), right.thumbnail_path.clone()),
                        score,
                    ));
                }
            }
            control.advance();
            pairs
        })
        .collect::<Vec<_>>();

    pairs.par_sort_unstable_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    pairs
}

#[cfg(test)]
mod tests;
