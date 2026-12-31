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
//!
//! **A dropped request is not an answer** (review 209, R1). A request
//! whose turn comes after it has stopped being wanted is never
//! decoded, and - just as importantly - never reported as
//! [`Unavailable`](Unavailable): [`PreviewOutcome::Cancelled`] is its
//! own outcome, handled by [`PreviewStore::apply_result`] by forgetting
//! the request ever happened, so the next time this path is wanted it
//! is asked for again, instead of wrongly showing "no preview" for a
//! file that was simply never tried.
//!
//! **Freshness never blocks on file I/O in `update`** (review 209,
//! R2). [`PreviewStore::invalidate_stale`] never touches the
//! filesystem - it only drops paths that left the map and marks the
//! ones that stayed for a check. The check itself (comparing the
//! file's current length/modification time against what it was
//! decoded against) runs in the decode worker, off the UI thread, the
//! next time that path is actually wanted; an unchanged file short-
//! circuits to [`PreviewOutcome::Unchanged`] without ever opening the
//! image, and a changed file's old `Shown` preview stays exactly as it
//! was until the new result replaces it - nothing flickers to
//! *Loading* just because a map rebuild happened.
//!
//! **Eviction never removes what is on screen** (review 209, R3).
//! [`PreviewStore::sync_wanted`] takes the visible range and the one-
//! screen-either-side margin as two separate lists: entries in the
//! visible list are never evicted, even if the visible list alone
//! would not fit the budget (that is reported, not silently patched
//! over by growing the budget); entries in the margin are evicted
//! farthest-from-view first (the margin list's own last elements,
//! since the caller orders it nearest-first); anything else cached is
//! evicted oldest-first. None of this depends on `HashMap` iteration
//! order.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use iced::Task;
use iced::widget::image::Handle;

use super::decode::{self, Decoded, Fit, Unavailable};

/// One preview's current state - what `media_preview::view` draws.
///
/// `Debug` (review 209, R9, correcting this comment's earlier claim):
/// `iced::widget::image::Handle` (inside `Shown`) already has its own
/// hand-written `Debug` (`iced_core` 0.14's own `image.rs`) that prints
/// only the handle's id and size, never pixels - safe to derive
/// through. Needed once a site's own cell type (`ImageCell`, R9) holds
/// a `Preview` directly and itself derives `Debug`.
#[derive(Clone, Debug)]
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
    /// Review 209, R2: the stat this path's current entry was decoded
    /// against, if it has one at all (`None` for a path with nothing
    /// shown yet, which always decodes - there is nothing to compare
    /// against, and nothing worth keeping unchanged). The worker
    /// compares the file's *current* stat against this before doing
    /// any real decoding work.
    previous_stat: Option<FileStat>,
}

/// Review 209, R21: the `side_px` a `Fit::Cover` request decoded at -
/// `None` for `Fit::Original`, which already holds every pixel the
/// source has and so can never be "too small" for a larger request.
fn requested_side_px(fit: Fit) -> Option<u32> {
    match fit {
        Fit::Original => None,
        Fit::Cover { side_px } => Some(side_px),
    }
}

/// What a decode attempt actually produced (review 209, R1/R2): not
/// just "decoded, or not" - a request can also come back
/// [`Cancelled`](Self::Cancelled) (no longer wanted by the time its
/// turn came) or [`Unchanged`](Self::Unchanged) (the file's stat still
/// matches what is already shown) without ever actually decoding
/// anything. Only [`Decoded`](Self::Decoded)/
/// [`Unavailable`](Self::Unavailable) change what `view()` draws; the
/// other two leave whatever `Preview` already existed exactly as it
/// was.
#[derive(Clone)]
enum PreviewOutcome {
    Decoded(Decoded),
    Unavailable(Unavailable),
    Cancelled,
    Unchanged,
}

impl std::fmt::Debug for PreviewOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Decoded(decoded) => f.debug_tuple("Decoded").field(decoded).finish(),
            Self::Unavailable(unavailable) => {
                f.debug_tuple("Unavailable").field(unavailable).finish()
            }
            Self::Cancelled => write!(f, "Cancelled"),
            Self::Unchanged => write!(f, "Unchanged"),
        }
    }
}

/// A decode's outcome, carrying enough to tell whether it is still
/// wanted (handoff §6.2, §6.4).
///
/// `Debug` is hand-written (review 209, R7): a derived one would print
/// every pixel of a successful decode through `PreviewOutcome::
/// Decoded`'s own `Decoded`, which already has the same fix.
#[derive(Clone)]
pub struct PreviewResult {
    path: PathBuf,
    generation: u64,
    outcome: PreviewOutcome,
    stat: Option<FileStat>,
    /// Review 209, R21: the fit this result's own request decoded at -
    /// carried all the way back from `PreviewRequest` so `apply_result`
    /// can record the `side_px` a `Decoded` outcome landed at, without
    /// `PreviewStore` having to go back through `in_flight` (already
    /// removed by the time the outcome is matched) to find it.
    fit: Fit,
}

impl std::fmt::Debug for PreviewResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewResult")
            .field("path", &self.path)
            .field("generation", &self.generation)
            .field("outcome", &self.outcome)
            .field("stat", &self.stat)
            .field("fit", &self.fit)
            .finish()
    }
}

/// Test-only instrumentation (review 209, R2's "count the decodes"):
/// every path `decode::decode` has actually been called with, by any
/// `PreviewStore` in this test binary. Compiles to nothing outside
/// `#[cfg(test)]` - production code is unaffected, and never branches
/// on whether it is being tested (review 209, R4's own point, applied
/// here too: the instrumentation is purely additive observation, not a
/// second code path).
///
/// A *log of paths*, not a single shared counter: `cargo test` runs
/// tests on multiple threads by default, and several tests in this file
/// exercise a real decode concurrently, each on its own temp-file path.
/// A single process-wide `AtomicUsize` (this module's own earlier
/// version, found flaky while verifying R9) cannot tell "this test's
/// one decode" apart from "some unrelated, concurrently-running test's
/// decode of a different file" - counting only entries equal to a
/// test's own (unique, freshly-made) path removes that race entirely,
/// with no `--test-threads=1` and no new dependency.
#[cfg(test)]
pub(crate) static DECODE_CALLS_FOR_TEST: std::sync::Mutex<Vec<std::path::PathBuf>> =
    std::sync::Mutex::new(Vec::new());

/// Test-only: how many times `path` specifically has been decoded, by
/// any store, since the test binary started.
#[cfg(test)]
pub(crate) fn decode_call_count_for_test(path: &Path) -> usize {
    DECODE_CALLS_FOR_TEST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|p| p.as_path() == path)
        .count()
}

/// Runs one decode off the UI thread, behind the shared semaphore.
/// Before actually decoding, it checks `still_wanted` again - a
/// request that is no longer wanted by the time its turn comes is
/// dropped **without decoding**, and reported as
/// [`PreviewOutcome::Cancelled`] (handoff §6.2; review 209 R1: never
/// as `Unavailable`). The result's own generation is checked again,
/// unconditionally, by [`PreviewStore::apply_result`] - this check is
/// purely the decode-avoidance half; correctness never depends on it
/// running at the right moment.
fn spawn_decode<M, F>(
    request: PreviewRequest,
    still_wanted: Arc<Mutex<HashMap<PathBuf, u64>>>,
    to_message: F,
) -> Task<M>
where
    M: Send + 'static,
    F: Fn(PreviewResult) -> M + Send + 'static,
{
    let PreviewRequest {
        path,
        fit,
        generation,
        previous_stat,
    } = request;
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
                return PreviewResult {
                    path,
                    generation,
                    outcome: PreviewOutcome::Cancelled,
                    stat: None,
                    fit,
                };
            }

            let decode_path = path.clone();
            let decode_fn = move || {
                let stat = stat_of(&decode_path);
                // Review 209, R2: an unchanged file is not decoded
                // again - `previous_stat.is_some()` is what tells a
                // genuinely-never-shown path (always decodes, nothing
                // to compare against) apart from a freshness recheck
                // of a path that already has something to show.
                if previous_stat.is_some() && stat == previous_stat {
                    return (PreviewOutcome::Unchanged, stat);
                }
                #[cfg(test)]
                DECODE_CALLS_FOR_TEST
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(decode_path.clone());
                let outcome = match decode::decode(&decode_path, fit) {
                    Ok(decoded) => PreviewOutcome::Decoded(decoded),
                    Err(unavailable) => PreviewOutcome::Unavailable(unavailable),
                };
                (outcome, stat)
            };
            // Review 209, R4: one path only - production always has a
            // Tokio runtime driving this (iced's own `tokio` feature),
            // so `spawn_blocking` is always available here. Headless
            // tests that run a `Task` to completion provide one too
            // now (`test_support::run_focus_task`/`run_task_for_test`).
            let (outcome, stat) = match tokio::task::spawn_blocking(decode_fn).await {
                Ok(result) => result,
                Err(_join_error) => (PreviewOutcome::Unavailable(Unavailable::Unreadable), None),
            };
            drop(permit);

            PreviewResult {
                path,
                generation,
                outcome,
                stat,
                fit,
            }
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
    /// Review 209, R2: set by `invalidate_stale` for every entry that
    /// stayed in the map; cleared once a fresh request for this path
    /// is actually issued. Never implies the file *did* change - only
    /// that it has not been checked since the last rebuild.
    needs_check: bool,
    /// Review 209, R21: the `side_px` this entry's `preview` was
    /// decoded at, if it was decoded as a `Fit::Cover` at all (`None`
    /// for a never-decoded entry, an `Unavailable` one, or one decoded
    /// as `Fit::Original`). `sync_wanted` compares this against the
    /// `side_px` it is now being asked for to tell a cell that has
    /// grown (needs a fresh, larger decode) from one that has only
    /// shrunk (the existing, larger decode is still good enough).
    decoded_side_px: Option<u32>,
}

/// The budgeted store: keyed by path, holding each path's current
/// [`Preview`] and the byte size of each `Shown` one.
///
/// `Clone` is hand-written, not derived (review 209, R5): a derived
/// clone would share this store's `wanted` map (an `Arc`), so two live
/// clones of the same dialog (`MediaFocusDialog`, `SimilarPairsDialog`
/// both already clone themselves elsewhere, e.g. to build an async
/// `Task`'s owned closure) would cancel each other's decode requests -
/// one clone's `sync_wanted` clearing the *shared* map out from under
/// the other's in-flight request, which that request's own worker
/// would then see as "no longer wanted" and wrongly report
/// `Cancelled`. See [`Clone::clone`] below for what a clone actually
/// gets.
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
    /// Review 209, R3: this store's own last-synced visible set and
    /// margin, kept so that `apply_result`'s own eviction call (which
    /// runs asynchronously, possibly well after the viewport that
    /// requested the decode has moved) can protect the same things
    /// `sync_wanted`'s own eviction call does - never an empty set.
    current_visible: HashSet<PathBuf>,
    /// Nearest-first, mirroring the caller's own order (handoff
    /// §6.4) - eviction removes from the *end* of this list first.
    current_margin_order: Vec<PathBuf>,
}

impl Clone for PreviewStore {
    /// A clone starts with its own fresh, empty `wanted` map and no
    /// outstanding `in_flight` requests (review 209, R5) - any request
    /// already in flight belongs to *this* store's own background
    /// task, tied to *this* store's own `wanted` `Arc`, and a clone's
    /// copy of that bookkeeping would never be resolved by anything
    /// (the task that will eventually resolve it reports back through
    /// whichever copy - the original - survives as a live, `update`-
    /// receiving value; see `apply_result`'s generation check, which a
    /// clone with no matching `in_flight` entry simply never matches,
    /// rather than silently reusing the original's by accident).
    /// Already-decoded previews (`entries`) are still copied, so a
    /// clone shows whatever this store already has immediately - only
    /// the "what is currently being asked for" bookkeeping starts
    /// over, the same way a freshly-constructed store would have none
    /// either.
    fn clone(&self) -> Self {
        Self {
            budget_bytes: self.budget_bytes,
            entries: self.entries.clone(),
            in_flight: HashMap::new(),
            wanted: Arc::new(Mutex::new(HashMap::new())),
            next_generation: self.next_generation,
            tick: self.tick,
            total_bytes: self.total_bytes,
            current_visible: HashSet::new(),
            current_margin_order: Vec::new(),
        }
    }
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
            current_visible: HashSet::new(),
            current_margin_order: Vec::new(),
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

    /// Whether `path` has ever been asked for by this store at all -
    /// an entry exists for it (`Loading`, `Shown` or `Unavailable`),
    /// unlike [`Self::preview`], which returns `Loading` both for
    /// "never asked" and "asked, still decoding" and so cannot tell
    /// those apart. Review 209, R9: lets a call site's own tests check
    /// *which* paths a `sync_wanted` actually requested without
    /// needing to run the `Task` it returned to completion.
    pub fn is_requested(&self, path: &Path) -> bool {
        self.entries.contains_key(path)
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    /// Asks for previews of exactly `visible_paths_in_order` (display
    /// order - the cells actually on screen right now) and
    /// `margin_paths_in_order` (the one-screen-either-side margin,
    /// nearest-first - handoff §6.4), decoding at `fit` whichever of
    /// them this store does not already hold fresh, and evicting over
    /// budget (review 209, R3): the visible set is **never** evicted;
    /// the margin is evicted farthest-from-view first; anything else
    /// cached (neither visible nor margin) goes first of all, oldest-
    /// wanted first.
    ///
    /// Call this with the real viewport's own visible range and margin
    /// (the caller's own job - this store does not know about
    /// viewports, scrollables or columns, module boundaries §11), and
    /// also whenever a programmatic scroll changes what is current:
    /// put that path in `visible_paths_in_order` too, even if the
    /// viewport math has not run again yet (handoff §6.4's "the
    /// current item's cell gets its preview").
    pub fn sync_wanted<M, F>(
        &mut self,
        visible_paths_in_order: &[PathBuf],
        margin_paths_in_order: &[PathBuf],
        fit: Fit,
        to_message: F,
    ) -> Task<M>
    where
        M: Send + 'static,
        F: Fn(PreviewResult) -> M + Send + Clone + 'static,
    {
        self.tick += 1;
        let tick = self.tick;

        self.current_visible = visible_paths_in_order.iter().cloned().collect();
        self.current_margin_order = margin_paths_in_order.to_vec();

        let mut wanted_guard = self
            .wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        wanted_guard.clear();

        let wanted_side_px = requested_side_px(fit);
        let mut tasks = Vec::new();
        for path in visible_paths_in_order
            .iter()
            .chain(margin_paths_in_order.iter())
        {
            if let Some(entry) = self.entries.get_mut(path) {
                entry.last_wanted_tick = tick;
            }

            // Review 209, R21: a cell that grew keeps its old, too-
            // small image until a fresh decode at the larger size
            // arrives - never the other way around (a smaller request
            // never discards a decode that is already big enough).
            let outgrew_decoded = self.entries.get(path).is_some_and(|entry| {
                wanted_side_px.is_some_and(|wanted| {
                    entry
                        .decoded_side_px
                        .is_some_and(|decoded| wanted > decoded)
                })
            });

            let needs_request = match self.entries.get(path) {
                None => true,
                Some(entry) => {
                    (matches!(entry.preview, Preview::Loading)
                        || entry.needs_check
                        || outgrew_decoded)
                        && !self.in_flight.contains_key(path)
                }
            };

            if needs_request {
                // A size-driven re-request always decodes for real,
                // even though the file itself has not changed - the
                // freshness check (`previous_stat`) compares the
                // file's own stat, not the size it was decoded at, and
                // would otherwise short-circuit to `Unchanged` and
                // leave the too-small image exactly as it was.
                let previous_stat = if outgrew_decoded {
                    None
                } else {
                    self.entries.get(path).and_then(|entry| entry.stat)
                };
                self.next_generation += 1;
                let generation = self.next_generation;
                self.in_flight.insert(path.clone(), generation);
                self.entries.entry(path.clone()).or_insert_with(|| Entry {
                    preview: Preview::Loading,
                    bytes: 0,
                    stat: None,
                    last_wanted_tick: tick,
                    needs_check: false,
                    decoded_side_px: None,
                });
                if let Some(entry) = self.entries.get_mut(path) {
                    entry.needs_check = false;
                }
                wanted_guard.insert(path.clone(), generation);
                tasks.push(spawn_decode(
                    PreviewRequest {
                        path: path.clone(),
                        fit,
                        generation,
                        previous_stat,
                    },
                    Arc::clone(&self.wanted),
                    to_message.clone(),
                ));
            } else if let Some(&generation) = self.in_flight.get(path) {
                wanted_guard.insert(path.clone(), generation);
            }
        }
        drop(wanted_guard);

        let protect = self.current_visible.clone();
        let margin_order = self.current_margin_order.clone();
        self.evict_to_budget(&protect, &margin_order);

        Task::batch(tasks)
    }

    /// Applies a decode's result if, and only if, it is still the
    /// outstanding request for its path (handoff §6.2: "a result that
    /// no longer matches is discarded"). A stale result - an older
    /// file's answer arriving after a newer request for the same path,
    /// or any result for a path this store no longer tracks at all
    /// (moved on, or dropped by a map rebuild) - changes nothing.
    pub fn apply_result(&mut self, result: PreviewResult) {
        let PreviewResult {
            path,
            generation,
            outcome,
            stat,
            fit,
        } = result;
        if self.in_flight.get(&path) != Some(&generation) {
            return;
        }
        self.in_flight.remove(&path);

        match outcome {
            PreviewOutcome::Cancelled => {
                // Review 209, R1: never stored as `Unavailable` - that
                // would show a false "can't be shown" for a file that
                // was simply never tried. A path with nothing to show
                // yet is forgotten outright, so the next `sync_wanted`
                // that wants it treats it as brand new and asks again.
                // A path that already had something to show (a
                // freshness recheck, R2, cancelled before it ran) is
                // left exactly as it was, just asked again later.
                let never_shown = self
                    .entries
                    .get(&path)
                    .is_none_or(|entry| matches!(entry.preview, Preview::Loading));
                if never_shown {
                    self.remove_entry(&path);
                } else if let Some(entry) = self.entries.get_mut(&path) {
                    entry.needs_check = true;
                }
                return;
            }
            PreviewOutcome::Unchanged => {
                // Review 209, R2: confirmed unchanged - nothing to
                // redraw, nothing to re-account in `total_bytes`. The
                // existing `Preview` (whatever it already was) is
                // exactly right as it stands.
                return;
            }
            PreviewOutcome::Decoded(decoded) => {
                let bytes = decoded.byte_size();
                let decoded_side_px = requested_side_px(fit);
                self.replace_entry(
                    path,
                    Preview::Shown(decoded.into_handle()),
                    bytes,
                    stat,
                    decoded_side_px,
                );
            }
            PreviewOutcome::Unavailable(unavailable) => {
                self.replace_entry(path, Preview::Unavailable(unavailable), 0, stat, None);
            }
        }

        // Review 209, R3: protect whatever this store was last asked
        // to show - never an empty set - so a decode landing after the
        // viewport moved on cannot evict something still on screen.
        let protect = self.current_visible.clone();
        let margin_order = self.current_margin_order.clone();
        self.evict_to_budget(&protect, &margin_order);
    }

    fn replace_entry(
        &mut self,
        path: PathBuf,
        preview: Preview,
        bytes: usize,
        stat: Option<FileStat>,
        decoded_side_px: Option<u32>,
    ) {
        self.total_bytes = self.total_bytes.saturating_sub(
            self.entries
                .get(&path)
                .map(|entry| entry.bytes as u64)
                .unwrap_or(0),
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
                needs_check: false,
                decoded_side_px,
            },
        );
    }

    fn remove_entry(&mut self, path: &Path) {
        if let Some(entry) = self.entries.remove(path) {
            self.total_bytes = self.total_bytes.saturating_sub(entry.bytes as u64);
        }
        self.in_flight.remove(path);
    }

    /// Clears every entry and every outstanding request - the whole
    /// store, for a dialog's own close (handoff §6.4: its budget "is
    /// dropped with the dialog").
    pub fn clear(&mut self) {
        self.entries.clear();
        self.in_flight.clear();
        self.total_bytes = 0;
        self.current_visible.clear();
        self.current_margin_order.clear();
        self.wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    /// The media viewer's main image (handoff §6.4): "one entry; the
    /// previous file's is dropped when it moves on." Drops every other
    /// entry and every other outstanding request outright, so an older
    /// file's late result finds nothing in `in_flight` to match and is
    /// discarded by `apply_result` regardless of its generation. Then
    /// requests `path` fresh, as the sole visible entry; there is no
    /// margin here, since there is only ever one image shown at a time.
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
        self.sync_wanted(std::slice::from_ref(&path), &[], fit, to_message)
    }

    /// Drops entries whose path is no longer in `still_present`
    /// (handoff §6.4: "an entry whose path left the map is dropped"),
    /// and marks every entry that stayed for a freshness check
    /// (review 209, R2) - **no file access here at all**. The real
    /// check (comparing the file's current length/modification time
    /// against what this entry was decoded against) runs in the
    /// decode worker, off the UI thread, the next time this path is
    /// actually wanted (`sync_wanted`); an unchanged file is not
    /// decoded again, and a changed one's old `Shown` preview - left
    /// completely untouched here - stays visible until the new result
    /// replaces it. Nothing flickers to `Loading` just because a
    /// rebuild happened.
    pub fn invalidate_stale<I: IntoIterator<Item = PathBuf>>(&mut self, still_present: I) {
        let still_present: HashSet<PathBuf> = still_present.into_iter().collect();

        self.entries.retain(|path, entry| {
            let keep = still_present.contains(path);
            if !keep {
                self.in_flight.remove(path);
                self.total_bytes = self.total_bytes.saturating_sub(entry.bytes as u64);
            }
            keep
        });

        for entry in self.entries.values_mut() {
            entry.needs_check = true;
        }
    }

    /// Evicts entries until back within budget, without ever touching
    /// anything in `protect` (review 209, R3: "cells in view are
    /// never evicted") - not even if `protect` alone is already over
    /// budget (this then simply returns still over budget; callers
    /// measure and report that, rather than this silently growing the
    /// budget to make it fit). Preference order for what goes first:
    ///
    /// 1. anything neither in `protect` nor in `margin_farthest_first`
    ///    at all (cached, but now entirely out of range) - oldest
    ///    `last_wanted_tick` first, ties (same tick) broken by path, so
    ///    this never depends on `HashMap` iteration order;
    /// 2. `margin_farthest_first`'s own entries, farthest from view
    ///    first - its *last* elements, since the caller orders it
    ///    nearest-first (handoff §6.4).
    fn evict_to_budget(&mut self, protect: &HashSet<PathBuf>, margin_farthest_first: &[PathBuf]) {
        if self.total_bytes <= self.budget_bytes {
            return;
        }

        let margin_set: HashSet<&PathBuf> = margin_farthest_first.iter().collect();
        let mut others: Vec<(PathBuf, u64)> = self
            .entries
            .iter()
            .filter(|(path, _)| !protect.contains(*path) && !margin_set.contains(path))
            .map(|(path, entry)| (path.clone(), entry.last_wanted_tick))
            .collect();
        others.sort_by(|(path_a, tick_a), (path_b, tick_b)| {
            tick_a.cmp(tick_b).then_with(|| path_a.cmp(path_b))
        });

        for (path, _) in others {
            if self.total_bytes <= self.budget_bytes {
                return;
            }
            self.remove_entry(&path);
        }

        for path in margin_farthest_first.iter().rev() {
            if self.total_bytes <= self.budget_bytes {
                return;
            }
            if !protect.contains(path) {
                self.remove_entry(path);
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
                    needs_check: false,
                    decoded_side_px: None,
                },
            );
            self.evict_to_budget(&std::collections::HashSet::new(), &[]);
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

        pub(crate) fn budget_bytes_for_test(&self) -> u64 {
            self.budget_bytes
        }

        /// Test-only: shrinks (or grows) the budget *without* running
        /// eviction - for a test that wants to set up several entries
        /// first (each `insert_shown_for_test` call evicts on its own,
        /// with no visible/margin protection yet) and only then exceed
        /// the budget once `sync_wanted`'s own protected eviction is
        /// what should react to it.
        pub(crate) fn set_budget_for_test(&mut self, budget_bytes: u64) {
            self.budget_bytes = budget_bytes;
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
            Self::make_result_with_fit_for_test(
                path,
                generation,
                outcome,
                stat,
                super::Fit::Original,
            )
        }

        /// Like [`Self::make_result_for_test`], but for a test (R21)
        /// that cares which `side_px` the result claims to have
        /// decoded at.
        pub(crate) fn make_result_with_fit_for_test(
            path: PathBuf,
            generation: u64,
            outcome: Result<Decoded, super::Unavailable>,
            stat: Option<super::FileStat>,
            fit: super::Fit,
        ) -> super::PreviewResult {
            let outcome = match outcome {
                Ok(decoded) => super::PreviewOutcome::Decoded(decoded),
                Err(unavailable) => super::PreviewOutcome::Unavailable(unavailable),
            };
            super::PreviewResult {
                path,
                generation,
                outcome,
                stat,
                fit,
            }
        }

        /// Test-only: a `Shown` entry with a real `stat`, so
        /// `invalidate_stale`'s freshness comparison has something
        /// meaningful to compare against (`insert_shown_for_test`
        /// leaves `stat: None`, which a freshness check would always
        /// treat as "nothing to compare against", not "unchanged").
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
