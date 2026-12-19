//! Cache control page (RFC 004).
//!
//! Shows a per-directory table of cached entries (file count, total
//! size, newest cached-at timestamp), with substring filtering,
//! per-row clearing, and a form to cache an arbitrary directory.

use std::path::{Path, PathBuf};

use arama_cache::{
    CacheConfig, CacheFootprint, CacheMaintenance, CachePruneReport, DbLocation, DirCacheSummary,
    ImageCacheReader, VideoCacheReader,
};
use arama_env::{cache_storage_path, cache_thumbnail_dir_path};
use iced::Task;

mod focus_ops;
pub mod message;
mod update;
mod view;

#[cfg(test)]
mod refresh_completion_leaves_only_the_filter_field_focused;
#[cfg(test)]
mod refresh_focuses_filter_field;
#[cfg(test)]
mod tests;

use message::{Internal, Message};
// T100 (handoff §6.3): the caller (`App`) picks which reason to show
// while a deferred indexing request waits - re-exported so it can name
// the type without reaching into this page's private `view` submodule.
pub use view::PendingIndexingReason;

/// One table row: per-directory aggregate, image + video merged.
#[derive(Debug, Clone)]
pub struct DirRow {
    pub dir_path: String,
    pub file_count: usize,
    pub total_size: u64,
    pub latest_cached_at: i64,
}

/// Loaded Cache page data: table rows plus actual storage footprint.
#[derive(Debug, Clone, Default)]
pub struct CacheLoad {
    pub rows: Vec<DirRow>,
    pub footprint: Option<CacheFootprint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheLoadError {
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct CachePage {
    /// Merged per-directory rows, sorted newest-first.
    rows: Vec<DirRow>,
    /// Substring filter (case-insensitive). Empty shows all rows.
    filter: String,
    /// Path input of the add-directory form.
    dir_input: String,
    /// One-off prune target in MiB.
    prune_target_input: String,
    /// Actual cache footprint from the last page reload.
    footprint: Option<CacheFootprint>,
    /// Most recent table/footprint reload failure.
    load_error: Option<String>,
    /// Result of the most recent prune operation.
    last_prune_report: Option<CachePruneReport>,
    /// True while a table reload is in flight.
    busy: bool,
    /// True once the page has loaded at least once; reload hooks in the
    /// app only fire after the first visit.
    loaded: bool,
}

impl CachePage {
    /// T105 rework (review 206 R3): the one-off prune-target text
    /// field (*Target*). *Prune*'s own fix (`app/src/core/update/
    /// cache.rs`, where the App-level disabling actually happens -
    /// `view()`'s `prune_enabled` depends on `idle`, which only the
    /// App's own `CacheActivity` can change) focuses this field once
    /// pruning starts and *Prune* itself is no longer a Tab stop.
    pub const PRUNE_TARGET_INPUT_ID: &'static str = "cache-page-prune-target-input";
    /// T105 rework (review 206 round 2/R7): *Prune* itself, newly given
    /// a stable id - until now it had none, only ever located by its
    /// position in a test (handoff §10 forbids that in production). The
    /// one place that reads this is `app/src/core/update/cache.rs`'s
    /// `handle_cache_prune_finished`, to clear Prune's own leftover
    /// focus once it is known to be re-enabled - see that handler's own
    /// comment for why.
    pub const PRUNE_BUTTON_ID: &'static str = "cache-page-prune-button";
    /// T105 rework (review 206 R3): the substring filter field
    /// (*Filter by path*). Both *Refresh* (below, fixed in this same
    /// crate - `busy` is this page's own field) and the per-row *Stop*
    /// (`app/src/core/update/cache.rs`, App-level, same reasoning as
    /// *Prune*) focus this field once the control that was pressed is
    /// no longer a Tab stop - never the row's own *Clear*, which
    /// deletes (handoff §10's own rule, restated by review 206 R3: "a
    /// successor is never one that deletes").
    pub const FILTER_INPUT_ID: &'static str = "cache-page-filter-input";
    /// T105 rework (review 206 round 2/R7): *Refresh* itself, newly
    /// given a stable id for the same reason `PRUNE_BUTTON_ID` was -
    /// read by this crate's own `cache_page/update.rs`, to clear
    /// Refresh's own leftover focus once `RowsLoaded` confirms it is
    /// re-enabled.
    pub const REFRESH_BUTTON_ID: &'static str = "cache-page-refresh-button";

    /// Async table reload: read both namespaces, merge per directory.
    pub fn load_task(&mut self) -> Task<Message> {
        self.busy = true;
        Task::perform(
            async { load_rows().map_err(|message| CacheLoadError { message }) },
            |load| Message::Internal(Internal::RowsLoaded(load)),
        )
    }

    /// Mark the start of a caching run for `dir` (drives the ⏳ row
    /// indicator, §6.1's `App::CacheActivity` is what actually gates the
    /// clear/cache buttons - this page no longer keeps its own copy of
    /// "what is running", T100). A placeholder row is inserted when the
    /// directory has no entries yet so it appears in the table
    /// immediately.
    pub fn run_started(&mut self, dir: PathBuf) {
        let canonical = dir.canonicalize().unwrap_or(dir);
        let key = canonical.to_string_lossy().into_owned();
        if !self.rows.iter().any(|r| r.dir_path == key) {
            self.rows.insert(
                0,
                DirRow {
                    dir_path: key,
                    file_count: 0,
                    total_size: 0,
                    latest_cached_at: 0,
                },
            );
        }
    }

    /// Whether `run_started` has already inserted a placeholder row for
    /// `dir_path` - a test seam (T100) confirming the Cache page's own
    /// bookkeeping actually ran, not only that `App::CacheActivity`
    /// changed (the two used to be set in separate places that could
    /// fall out of step - handoff §2's own bug).
    pub fn has_row_for(&self, dir_path: &str) -> bool {
        self.rows.iter().any(|r| r.dir_path == dir_path)
    }

    pub fn prune_finished(&mut self, report: Option<CachePruneReport>) {
        self.last_prune_report = report;
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// T100 (handoff §6.2): whether "Cache this dir" (and each row's own
    /// re-index, the same control) may be pressed right now - exactly
    /// the condition `view()` uses for its `on_press_maybe`. `idle`/
    /// `indexing_path` are the same values `view()` receives, derived
    /// from `App::CacheActivity` - enabled while `Idle` or already
    /// `Indexing` (replaces the run), disabled only while
    /// `Pruning`/`Deleting`.
    pub fn cache_this_dir_enabled(idle: bool, indexing_path: Option<&Path>) -> bool {
        idle || indexing_path.is_some()
    }

    /// T100 (handoff §6.2): whether Prune may be pressed right now -
    /// enabled only while `Idle` and the one-off byte target parses.
    pub fn prune_enabled(&self, idle: bool) -> bool {
        idle && parse_mib_target(&self.prune_target_input).is_some()
    }
}

pub(super) fn parse_mib_target(input: &str) -> Option<u64> {
    let value: f64 = input.trim().parse().ok()?;
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    Some((value * 1024.0 * 1024.0).round() as u64)
}

/// Load and merge per-directory summaries from both cache namespaces.
fn load_rows() -> Result<CacheLoad, String> {
    use std::collections::BTreeMap;

    let location = DbLocation::Custom(cache_storage_path().map_err(|err| err.to_string())?);
    let thumbnail_dir = cache_thumbnail_dir_path().map_err(|err| err.to_string())?;
    let config = CacheConfig {
        db_location: location.clone(),
        ..CacheConfig::default()
    };

    let image = ImageCacheReader::as_session(arama_cache::ImageCacheConfig {
        cache_config: config.clone(),
    })
    .map_err(|err| err.to_string())?
    .summarize_by_dir()
    .map_err(|err| err.to_string())?;
    let video = VideoCacheReader::as_session(arama_cache::VideoCacheConfig {
        cache_config: config,
        ffmpeg_path: None,
    })
    .map_err(|err| err.to_string())?
    .summarize_by_dir()
    .map_err(|err| err.to_string())?;

    // Merge: sum counts and sizes; keep the newest timestamp.
    let mut merged: BTreeMap<String, DirRow> = BTreeMap::new();
    for s in image.into_iter().chain(video) {
        merge_summary(&mut merged, s);
    }

    let mut rows: Vec<DirRow> = merged.into_values().collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.latest_cached_at));
    let footprint = CacheMaintenance::onetime(location, Some(thumbnail_dir))
        .map_err(|err| err.to_string())?
        .footprint()
        .map_err(|err| err.to_string())?;
    Ok(CacheLoad {
        rows,
        footprint: Some(footprint),
    })
}

fn merge_summary(map: &mut std::collections::BTreeMap<String, DirRow>, s: DirCacheSummary) {
    map.entry(s.dir_path.clone())
        .and_modify(|row| {
            row.file_count += s.file_count;
            row.total_size += s.total_size;
            row.latest_cached_at = row.latest_cached_at.max(s.latest_cached_at);
        })
        .or_insert(DirRow {
            dir_path: s.dir_path,
            file_count: s.file_count,
            total_size: s.total_size,
            latest_cached_at: s.latest_cached_at,
        });
}
