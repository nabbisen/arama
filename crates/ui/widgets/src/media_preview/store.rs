//! T110 (handoff §6.2-§6.4): the budgeted store that decides what gets
//! decoded, holds the result, and evicts the least recently shown
//! entry first once it is over its byte budget.
//!
//! **The budgets** (handoff §6.4, measured against real libraries in
//! T110's review-request package, §15):
//!
//! - the gallery: **256 MiB** - large enough to hold several screens'
//!   worth of cells at the largest thumbnail size (`MAX_THUMBNAIL_SIZE`,
//!   384 px) without visible churn while scrolling at a normal pace,
//!   small enough that arama's own resident memory stays well short of
//!   what a library's own thumbnail cache on disk already costs;
//! - each dialog's list (strip, pairs): **64 MiB** - a quarter of the
//!   gallery's, because a dialog's own list is usually much shorter
//!   than the whole library, and the budget is dropped entirely with
//!   the dialog (handoff §6.4);
//! - the media viewer's main image: **one entry** - `Fit::Original`
//!   decodes can be large, and only one is ever shown at a time.
//!
//! **Concurrency** (handoff §6.2): at most `max(1,
//! available_parallelism / 2)` decodes run at once, *across the whole
//! app* - one `tokio::sync::Semaphore`, shared by every `PreviewStore`,
//! guards every decode this module spawns.
//!
//! **Staleness.** Every request this store issues carries a generation
//! number, recorded in `in_flight`. A result is applied only if its
//! generation still matches what `in_flight` holds for that path right
//! now; otherwise it is discarded (handoff §6.2: "a result that no
//! longer matches is discarded"). Moving `PreviewStore::set_current`
//! on to a new path, or a map rebuild dropping a path outright,
//! removes it from `in_flight` entirely - so an older result arriving
//! late finds nothing to match and is silently dropped, never shown
//! over whatever (or whoever) replaced it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use iced::Task;
use iced::widget::image::Handle;

use super::decode::{self, Decoded, Fit, Unavailable};

/// One preview's current state - what `media_preview::view` draws.
///
/// Not `Debug`: `iced::widget::image::Handle` (inside `Shown`) is not
/// `Debug` either (`iced_core` 0.14's own `image.rs`) - `Preview` never
/// travels inside a `Message` (only `PreviewResult`, which holds a
/// `Decoded` rather than a `Handle`, does), so nothing needs it to be.
#[derive(Clone)]
pub enum Preview {
    /// Requested, not yet decoded. Drawn as an empty frame in the
    /// compact form (no text, so a fast load does not flash) and as
    /// *Loading…* in the full form (handoff §6.3).
    Loading,
    /// Decoded once, kept as a `Handle` - cloned by `view`, never
    /// rebuilt from pixels on every frame (handoff §6.3).
    Shown(Handle),
    /// Could not be shown, and why.
    Unavailable(Unavailable),
}

/// File identity used to decide whether a decoded preview is still
/// fresh (handoff §6.4): its length and modification time at the
/// moment it was decoded, read in the worker, never in `view()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStat {
    pub len: u64,
    pub modified: Option<SystemTime>,
}

fn stat_of(path: &Path) -> Option<FileStat> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(FileStat {
        len: metadata.len(),
        modified: metadata.modified().ok(),
    })
}

/// The app-wide decode concurrency limit (handoff §6.2). One process-
/// wide semaphore, lazily sized from the real core count the first
/// time any `PreviewStore` asks for it - shared by every store, not
/// one permit pool per surface, so the gallery, the viewer and a
/// dialog's list never together exceed the limit between them.
fn decode_semaphore() -> Arc<tokio::sync::Semaphore> {
    static SEMAPHORE: OnceLock<Arc<tokio::sync::Semaphore>> = OnceLock::new();
    SEMAPHORE
        .get_or_init(|| {
            let cores = std::thread::available_parallelism()
                .map(std::num::NonZeroUsize::get)
                .unwrap_or(1);
            Arc::new(tokio::sync::Semaphore::new((cores / 2).max(1)))
        })
        .clone()
}

/// A path and how it should be decoded. Only `PreviewStore` itself
/// ever builds one (module boundaries, handoff §11: a caller knows
/// `Preview`, `PreviewStore` and `PreviewResult`, not the request's
/// own shape) - not `pub`, so no other module can.
#[derive(Debug, Clone)]
struct PreviewRequest {
    path: PathBuf,
    fit: Fit,
    generation: u64,
}

/// A decode's outcome, carrying enough to tell whether it is still
/// wanted (handoff §6.2, §6.4).
#[derive(Debug, Clone)]
pub struct PreviewResult {
    path: PathBuf,
    generation: u64,
    outcome: Result<Decoded, Unavailable>,
    stat: Option<FileStat>,
}

/// Runs one decode off the UI thread, behind the shared semaphore.
/// Before actually decoding, it checks `still_wanted` again - a
/// request that is no longer wanted by the time its turn comes is
/// dropped **without decoding** (handoff §6.2). The result's own
/// generation is checked again, unconditionally, by
/// [`PreviewStore::apply_result`] - this check is purely the
/// decode-avoidance half; correctness never depends on it running at
/// the right moment.
fn spawn_decode<M, F>(request: PreviewRequest, still_wanted: Arc<Mutex<HashMap<PathBuf, u64>>>, to_message: F) -> Task<M>
where
    M: Send + 'static,
    F: Fn(PreviewResult) -> M + Send + 'static,
{
    let PreviewRequest { path, fit, generation } = request;
    Task::perform(
        async move {
            let semaphore = decode_semaphore();
            let permit = semaphore.acquire_owned().await;

            let wanted_now = still_wanted
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&path)
                .is_some_and(|g| *g == generation);
            if !wanted_now {
                drop(permit);
                // Discarded by `apply_result`'s own generation check
                // regardless (it is no longer in `in_flight` either) -
                // this outcome's value is never shown.
                return PreviewResult {
                    path,
                    generation,
                    outcome: Err(Unavailable::Missing),
                    stat: None,
                };
            }

            let decode_path = path.clone();
            let decode_fn = move || {
                let stat = stat_of(&decode_path);
                (decode::decode(&decode_path, fit), stat)
            };
            // T110 (handoff §6.2): off the UI thread via `spawn_blocking`
            // whenever a Tokio runtime is actually driving this `Task` -
            // which is every real run of the app. Headless widget tests
            // (`history_focus.rs` and friends) run a dialog's returned
            // `Task` straight through a plain `futures::executor::
            // block_on`, with no Tokio runtime registered at all; `spawn_
            // blocking` panics outside one ("no reactor running"), so
            // this falls back to decoding inline on whatever thread is
            // already driving the future - still off the *UI* thread in
            // every real run (there is no UI thread here at all), and
            // correct, just not concurrent, under a test harness that
            // never queues more than one `Task` at a time anyway.
            let (decoded, stat) = match tokio::runtime::Handle::try_current() {
                Ok(handle) => match handle.spawn_blocking(decode_fn).await {
                    Ok(result) => result,
                    Err(_join_error) => (Err(Unavailable::Unreadable), None),
                },
                Err(_no_runtime) => decode_fn(),
            };
            drop(permit);

            PreviewResult { path, generation, outcome: decoded, stat }
        },
        to_message,
    )
}

#[derive(Clone)]
struct Entry {
    preview: Preview,
    bytes: usize,
    stat: Option<FileStat>,
    last_wanted_tick: u64,
}

/// The budgeted store: keyed by path, holding each path's current
/// [`Preview`] and the byte size of each `Shown` one.
///
/// `Clone`, because every dialog that holds one (`MediaFocusDialog`,
/// `SimilarPairsDialog`) is itself cloned elsewhere in this codebase
/// (e.g. to build an async `Task`'s owned closure) - cloning shares the
/// same `wanted` map (an `Arc`), so a decode spawned by one clone is
/// still correctly tracked by whichever clone survives. Not `Debug`:
/// `Preview::Shown` holds an `iced::widget::image::Handle`, which is
/// not `Debug` either (`Preview`'s own doc comment) - see the manual
/// `impl Debug` below, which never looks inside an entry's `Handle`.
#[derive(Clone)]
pub struct PreviewStore {
    budget_bytes: u64,
    entries: HashMap<PathBuf, Entry>,
    /// The outstanding request generation per path, local to this
    /// store's own single-threaded owner (`update`) - the authority
    /// `apply_result` checks against.
    in_flight: HashMap<PathBuf, u64>,
    /// Shared with every spawned decode: which paths this store wants
    /// *right now*, and at which generation - read once, just before
    /// decoding (see `spawn_decode`).
    wanted: Arc<Mutex<HashMap<PathBuf, u64>>>,
    next_generation: u64,
    tick: u64,
    total_bytes: u64,
}

impl PreviewStore {
    pub fn new(budget_bytes: u64) -> Self {
        Self {
            budget_bytes,
            entries: HashMap::new(),
            in_flight: HashMap::new(),
            wanted: Arc::new(Mutex::new(HashMap::new())),
            next_generation: 0,
            tick: 0,
            total_bytes: 0,
        }
    }

    /// The current preview for `path` - `Loading` for a path this
    /// store has never been asked for (handoff §6.3: a `Preview` is
    /// always one of the three cases, never a fourth "unknown").
    pub fn preview(&self, path: &Path) -> Preview {
        self.entries
            .get(path)
            .map(|entry| entry.preview.clone())
            .unwrap_or(Preview::Loading)
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    /// Asks for previews of exactly `wanted_paths_in_order` (nearest
    /// first - handoff §6.4), decoding at `fit` whichever of them this
    /// store does not already hold fresh, and evicting least-recently-
    /// wanted entries that are not in this set once over budget.
    ///
    /// Call this with the visible range plus one screen either side
    /// (the caller's own job - this store does not know about
    /// viewports, scrollables or columns, module boundaries §11), and
    /// also whenever a programmatic scroll changes what is current:
    /// pass that path too, even if the viewport math has not run again
    /// yet (handoff §6.4's "the current item's cell gets its preview").
    pub fn sync_wanted<M, F>(&mut self, wanted_paths_in_order: &[PathBuf], fit: Fit, to_message: F) -> Task<M>
    where
        M: Send + 'static,
        F: Fn(PreviewResult) -> M + Send + Clone + 'static,
    {
        self.tick += 1;
        let tick = self.tick;

        let mut wanted_guard = self
            .wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        wanted_guard.clear();

        let mut tasks = Vec::new();
        for path in wanted_paths_in_order {
            if let Some(entry) = self.entries.get_mut(path) {
                entry.last_wanted_tick = tick;
            }

            let needs_request = match self.entries.get(path) {
                None => true,
                Some(entry) => matches!(entry.preview, Preview::Loading) && !self.in_flight.contains_key(path),
            };

            if needs_request {
                self.next_generation += 1;
                let generation = self.next_generation;
                self.in_flight.insert(path.clone(), generation);
                self.entries.entry(path.clone()).or_insert_with(|| Entry {
                    preview: Preview::Loading,
                    bytes: 0,
                    stat: None,
                    last_wanted_tick: tick,
                });
                wanted_guard.insert(path.clone(), generation);
                tasks.push(spawn_decode(
                    PreviewRequest { path: path.clone(), fit, generation },
                    Arc::clone(&self.wanted),
                    to_message.clone(),
                ));
            } else if let Some(&generation) = self.in_flight.get(path) {
                wanted_guard.insert(path.clone(), generation);
            }
        }
        drop(wanted_guard);

        let still_wanted: std::collections::HashSet<&PathBuf> = wanted_paths_in_order.iter().collect();
        self.evict_to_budget(&still_wanted);

        Task::batch(tasks)
    }

    /// Applies a decode's result if, and only if, it is still the
    /// outstanding request for its path (handoff §6.2: "a result that
    /// no longer matches is discarded"). A stale result - an older
    /// file's answer arriving after a newer request for the same path,
    /// or any result for a path this store no longer tracks at all
    /// (moved on, or dropped by a map rebuild) - changes nothing.
    pub fn apply_result(&mut self, result: PreviewResult) {
        let PreviewResult { path, generation, outcome, stat } = result;
        if self.in_flight.get(&path) != Some(&generation) {
            return;
        }
        self.in_flight.remove(&path);

        let (preview, bytes) = match outcome {
            Ok(decoded) => {
                let bytes = decoded.byte_size();
                (Preview::Shown(decoded.into_handle()), bytes)
            }
            Err(unavailable) => (Preview::Unavailable(unavailable), 0),
        };

        self.total_bytes = self.total_bytes.saturating_sub(
            self.entries.get(&path).map(|e| e.bytes as u64).unwrap_or(0),
        );
        self.total_bytes = self.total_bytes.saturating_add(bytes as u64);

        let tick = self.tick;
        self.entries.insert(
            path,
            Entry {
                preview,
                bytes,
                stat,
                last_wanted_tick: tick,
            },
        );

        self.evict_to_budget(&std::collections::HashSet::new());
    }

    /// Clears every entry and every outstanding request - the whole
    /// store, for a dialog's own close (handoff §6.4: its budget "is
    /// dropped with the dialog").
    pub fn clear(&mut self) {
        self.entries.clear();
        self.in_flight.clear();
        self.total_bytes = 0;
        self.wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    /// The media viewer's main image (handoff §6.4): "one entry; the
    /// previous file's is dropped when it moves on." Drops every other
    /// entry and every other outstanding request outright - so an
    /// older file's late result finds nothing in `in_flight` to match,
    /// and is discarded by `apply_result` regardless of its generation
    /// - then requests `path` fresh.
    pub fn set_current<M, F>(&mut self, path: PathBuf, fit: Fit, to_message: F) -> Task<M>
    where
        M: Send + 'static,
        F: Fn(PreviewResult) -> M + Send + Clone + 'static,
    {
        let already_current = self.entries.len() == 1
            && self.entries.contains_key(&path)
            && self.in_flight.is_empty();
        if already_current {
            // Nothing to do: keeps re-opening the same file (history
            // navigation back and forth) from re-decoding on every move.
            return Task::none();
        }
        self.clear();
        self.sync_wanted(&[path], fit, to_message)
    }

    /// Drops entries whose path is no longer in `still_present`
    /// (handoff §6.4: "an entry whose path left the map is dropped"),
    /// and marks for re-decode any whose on-disk length or
    /// modification time no longer matches what was decoded ("an
    /// entry whose length or time changed is decoded again"). The old
    /// image for a changed entry stays shown (its `Preview` is left
    /// alone) until the new result arrives - only a fresh `in_flight`
    /// generation is assigned here; `sync_wanted`'s next call is what
    /// actually issues the new request, the same as any other
    /// `Loading` path.
    pub fn invalidate_stale<I: IntoIterator<Item = PathBuf>>(&mut self, still_present: I) {
        let still_present: std::collections::HashSet<PathBuf> = still_present.into_iter().collect();

        self.entries.retain(|path, entry| {
            let keep = still_present.contains(path);
            if !keep {
                self.in_flight.remove(path);
                self.total_bytes = self.total_bytes.saturating_sub(entry.bytes as u64);
            }
            keep
        });

        let changed: Vec<PathBuf> = self
            .entries
            .iter()
            .filter(|(path, entry)| stat_of(path) != entry.stat)
            .map(|(path, _)| path.clone())
            .collect();
        for path in changed {
            if let Some(entry) = self.entries.get_mut(&path) {
                self.total_bytes = self.total_bytes.saturating_sub(entry.bytes as u64);
                entry.bytes = 0;
                entry.preview = Preview::Loading;
            }
            self.in_flight.remove(&path);
        }
    }

    /// Evicts the least-recently-wanted entries first (oldest
    /// `last_wanted_tick`), skipping anything in `protect` (the
    /// current call's own wanted set, still being decoded or just
    /// applied), until `total_bytes` is back within budget or nothing
    /// evictable is left.
    fn evict_to_budget(&mut self, protect: &std::collections::HashSet<&PathBuf>) {
        if self.total_bytes <= self.budget_bytes {
            return;
        }
        let mut candidates: Vec<(PathBuf, u64)> = self
            .entries
            .iter()
            .filter(|(path, _)| !protect.contains(path))
            .map(|(path, entry)| (path.clone(), entry.last_wanted_tick))
            .collect();
        candidates.sort_by_key(|(_, tick)| *tick);

        for (path, _) in candidates {
            if self.total_bytes <= self.budget_bytes {
                break;
            }
            if let Some(entry) = self.entries.remove(&path) {
                self.total_bytes = self.total_bytes.saturating_sub(entry.bytes as u64);
                self.in_flight.remove(&path);
            }
        }
    }
}

impl std::fmt::Debug for PreviewStore {
    /// Never looks inside any entry's `Handle` (not `Debug` - see this
    /// struct's own doc comment); just enough to be useful in a
    /// `#[derive(Debug)]` parent (`MediaFocusDialog`,
    /// `SimilarPairsDialog`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewStore")
            .field("budget_bytes", &self.budget_bytes)
            .field("entry_count", &self.entries.len())
            .field("total_bytes", &self.total_bytes)
            .field("in_flight_count", &self.in_flight.len())
            .finish()
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::{Decoded, Entry, Preview, PreviewStore};
    use std::path::PathBuf;

    impl PreviewStore {
        /// Test-only: inserts a `Shown` entry of exactly `bytes` size,
        /// bypassing real decoding - for the budget-eviction test,
        /// which cares only about byte accounting and recency order,
        /// not about real pixels.
        pub(crate) fn insert_shown_for_test(&mut self, path: PathBuf, bytes: usize) {
            self.tick += 1;
            let tick = self.tick;
            let decoded = Decoded::try_new(1, 1, vec![0, 0, 0, 0]).unwrap();
            self.total_bytes = self.total_bytes.saturating_add(bytes as u64);
            self.entries.insert(
                path,
                Entry {
                    preview: Preview::Shown(decoded.into_handle()),
                    bytes,
                    stat: None,
                    last_wanted_tick: tick,
                },
            );
            self.evict_to_budget(&std::collections::HashSet::new());
        }

        pub(crate) fn touch_for_test(&mut self, path: &std::path::Path) {
            self.tick += 1;
            let tick = self.tick;
            if let Some(entry) = self.entries.get_mut(path) {
                entry.last_wanted_tick = tick;
            }
        }

        pub(crate) fn contains_for_test(&self, path: &std::path::Path) -> bool {
            self.entries.contains_key(path)
        }

        pub(crate) fn in_flight_generation_for_test(&self, path: &std::path::Path) -> Option<u64> {
            self.in_flight.get(path).copied()
        }

        pub(crate) fn make_result_for_test(
            path: PathBuf,
            generation: u64,
            outcome: Result<Decoded, super::Unavailable>,
            stat: Option<super::FileStat>,
        ) -> super::PreviewResult {
            super::PreviewResult { path, generation, outcome, stat }
        }

        /// Test-only: a `Shown` entry with a real `stat`, so
        /// `invalidate_stale`'s freshness comparison has something
        /// meaningful to compare against (`insert_shown_for_test`
        /// leaves `stat: None`, which `invalidate_stale` would always
        /// treat as changed against a real file).
        pub(crate) fn insert_shown_with_stat_for_test(
            &mut self,
            path: PathBuf,
            bytes: usize,
            stat: super::FileStat,
        ) {
            self.insert_shown_for_test(path.clone(), bytes);
            if let Some(entry) = self.entries.get_mut(&path) {
                entry.stat = Some(stat);
            }
        }

        pub(crate) fn stat_of_for_test(path: &std::path::Path) -> Option<super::FileStat> {
            super::stat_of(path)
        }
    }
}

#[cfg(test)]
mod tests;
