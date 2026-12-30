use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use arama_ai::{
    model::model_container::clip,
    pipeline::encode::image::embeddings::{EmbeddingRunReport, image_embedding},
};
use arama_cache::{
    CacheMaintenance, CachePruneRequest, DbLocation, ImageCacheReader, ImageCacheWriter,
    LookupResult, UpsertImageRequest, VideoCacheReader,
};
use arama_env::{
    IMAGE_EXTENSION_ALLOWLIST, VIDEO_EXTENSION_ALLOWLIST, cache_dir, cache_storage_path,
    cache_thumbnail_dir_path, diagnostic,
};
use arama_i18n::{t, t_with};
use arama_ui_main::focus::unfocus_stale;
use arama_ui_main::views::cache_page;
use arama_ui_widgets::dialog::settings_dialog;
use iced::Task;
use iced::widget::operation::focus;
use swdir::{DirNode, FilterRule, Recurse, Swdir};

use super::super::{
    ActivityRefused, App, CacheActivity, PendingIndexing,
    message::{Message, ThumbnailPhaseResult},
};

/// RFC 047 S3.2: how many `UpsertImageRequest`s one `spawn_blocking` call
/// processes before the loop in `handle_cache_require` checks whether it
/// should stop. Each chunk's own rayon fan-out (inside `upsert_all`) is
/// not itself interruptible once dispatched - this is the bound on how
/// much work can still be "in flight and unstoppable" at the moment Stop
/// is pressed. Picked empirically (T061 review package): small enough to
/// keep that bound well under a second on real files, large enough that
/// per-chunk dispatch and SQLite-write overhead stay a small fraction of
/// total run time on a steady-state (already-cached) re-index.
const THUMBNAIL_CHUNK_SIZE: usize = 24;

/// RFC 047 S3.1/S3.2: the thumbnail phase, extracted to a free function
/// (rather than inlined in `handle_cache_require`'s `Task::perform`) so
/// it can be driven directly by a manual `tokio` runtime in tests -
/// `iced::Task` has no public API to poll one to completion outside the
/// real application executor, but a plain `async fn` needs none.
///
/// Chunked so there is an `.await` point between groups of files, which
/// is what lets dropping the `Task` built around this (Stop, or a
/// directory switch) actually stop the *next* chunk from ever being
/// dispatched - the previous whole-batch `upsert_all` call had no await
/// point anywhere inside it, so `Task::abortable()`'s drop had nothing to
/// act on and the phase ran to completion regardless of Stop.
///
/// `cancel_flag` is checked explicitly rather than relying only on that
/// drop, because it is the authoritative, directly-testable signal: a
/// chunk already dispatched to `spawn_blocking` keeps running on its own
/// thread even after this future stops being polled (that is what "rayon
/// work already dispatched... continues" means in practice), so checking
/// the flag *before* the next chunk's `spawn_blocking` call is what
/// actually bounds how much further work can start.
async fn run_thumbnail_phase(
    dir_node: DirNode,
    cancel_flag: Arc<AtomicBool>,
) -> ThumbnailPhaseResult {
    run_thumbnail_phase_with_hook(dir_node, cancel_flag, |_cumulative_results| {}).await
}

/// The real body, parameterized by a hook called with the cumulative
/// result count after every chunk. `run_thumbnail_phase` passes a no-op
/// in production - the hook exists only so a test can observe real
/// progress and act on it (review 161 #5: cancel once a chunk has
/// actually finished, not after a fixed sleep, which a faster or slower
/// machine could make pass or fail without any code change).
async fn run_thumbnail_phase_with_hook(
    dir_node: DirNode,
    cancel_flag: Arc<AtomicBool>,
    mut after_chunk: impl FnMut(usize),
) -> ThumbnailPhaseResult {
    // T069: these two opens used to both collapse into an empty `vec![]`,
    // indistinguishable from "nothing to do" once it reached
    // `handle_thumbnail_cache_finished` - a permissions problem, a full
    // disk, a corrupt database, or a schema this build does not
    // recognise (the T067 one-way v6 migration makes the last one a real
    // case, not a hypothetical) then surfaced nothing at all. Each `Err`
    // here carries an already-localized body naming which open failed,
    // the same two-way split the reload phase makes one level up between
    // its image/video readers.
    let cache_path = cache_storage_path().map_err(|err| {
        format!(
            "{}: {err}",
            t("toast.indexing_unavailable.storage_path.body")
        )
    })?;
    let writer = ImageCacheWriter::onetime(arama_cache::DbLocation::Custom(cache_path))
        .map_err(|err| format!("{}: {err}", t("toast.indexing_unavailable.writer.body")))?;
    let paths = dir_node.flatten_paths();

    let mut results: Vec<(PathBuf, Arc<arama_cache::Result<()>>)> = Vec::new();
    for path_chunk in paths.chunks(THUMBNAIL_CHUNK_SIZE) {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        let chunk: Vec<UpsertImageRequest> = path_chunk
            .iter()
            .map(|path| UpsertImageRequest {
                path: path.to_path_buf(),
                clip_vector: None,
            })
            .collect();
        let writer = writer.clone();
        let Ok(chunk_results) = tokio::task::spawn_blocking(move || writer.upsert_all(chunk)).await
        else {
            // The blocking task panicked. Keep whatever earlier chunks
            // already produced rather than losing it too, and stop - a
            // panic means something is genuinely wrong, not a reason to
            // keep dispatching more chunks against it.
            break;
        };
        results.extend(chunk_results.into_iter().map(|(p, r)| (p, Arc::new(r))));
        after_chunk(results.len());
    }
    Ok(results)
}

impl App {
    pub(super) fn handle_cache_require(
        &mut self,
        target: Option<DirNode>,
        run: u64,
    ) -> Task<Message> {
        // Review 201 R5: checked FIRST, before touching any state.
        // `run` is the identity `begin_indexing` assigned to whichever
        // start queued this message. An earlier version of this
        // handler instead read the current run back off
        // `self.cache_activity`, under the comment "every call site
        // reaches this handler synchronously, right after
        // `begin_indexing`" - that is false: every start path returns
        // `Task::done(Message::CacheRequire { .. })`, a separate
        // message the runtime can reorder relative to other messages.
        // Two quick folder selections (select A, then B before either
        // `CacheRequire` is handled) each queue one of these; the
        // first one handled would otherwise read back the NOW-current
        // run (B's) and start a thumbnail task for A mislabeled as
        // B's run - a second, unstoppable task that also, on
        // completion, incorrectly ends B's still-running indexing.
        // Checking the run here, instead, means a message belonging
        // to an already-replaced run starts nothing at all, the same
        // guarantee `ThumbnailCacheFinished`/`EmbeddingCacheFinished`
        // already have (R1).
        if !self.cache_activity.is_current_indexing_run(run) {
            diagnostic(&format!(
                "stale CacheRequire for run {run} dropped: cache_activity is no longer that run"
            ));
            return Task::none();
        }

        // Review 161, "smaller": every run-start path dispatches
        // `Message::CacheRequire`, which always lands here - the one
        // choke point - so this is where a stale `embedding_completed`
        // from a previous run must be cleared, rather than at each of
        // the six call sites individually. `abort_indexing`'s two
        // callers (`on_dir_changed`, `on_cache_page_request`) already
        // clear it before getting here; the three settings-triggered
        // paths in `component.rs` do not, since they only start a run
        // when nothing was already processing and so never had a task
        // to abort.
        self.embedding_completed = false;
        self.header.set_similar_pairs_available(false);

        let node = target.or_else(|| self.dir_node.clone());
        if let Some(dir_node) = node {
            // Review 201 R5, defensive: the `is_current_indexing_run`
            // check above means at most one `CacheRequire` per run can
            // ever reach this branch, so `task_handle` should always
            // be `None` here already. If it is not - a path this
            // review did not anticipate - the old task must not be
            // left running, unstoppable, out of reach: abort it and
            // signal its own `cancel_flag` before replacing either,
            // and log it, since this is not supposed to happen.
            if let Some(old_handle) = self.task_handle.take() {
                diagnostic(
                    "handle_cache_require starting a new task while task_handle was still \
                     Some - aborting the old one defensively; this should not happen after \
                     the is_current_indexing_run check above",
                );
                old_handle.abort();
                if let Some(old_flag) = self.cancel_flag.take() {
                    old_flag.store(true, Ordering::Relaxed);
                }
            }
            let cancel_flag = Arc::new(AtomicBool::new(false));
            self.cancel_flag = Some(cancel_flag.clone());
            let (task, handle) =
                Task::perform(run_thumbnail_phase(dir_node, cancel_flag), move |ret| {
                    Message::ThumbnailCacheFinished(ret, run)
                })
                .abortable();
            self.task_handle = Some(handle);
            task
        } else {
            self.cache_activity.finish_indexing(run).expect(
                "is_current_indexing_run(run) was confirmed true above, and nothing \
                 synchronous in between could have changed cache_activity",
            );
            self.sync_aside_processing();
            self.start_pending_indexing()
        }
    }

    pub(super) fn handle_thumbnail_cache_finished(
        &mut self,
        ret: ThumbnailPhaseResult,
        run: u64,
    ) -> Task<Message> {
        // Review 201 R1: `run` may not be the run that is current any
        // more - the single-task rule lets a newer run replace this
        // one (a different folder chosen, or a Settings change) before
        // this completion arrives, since nothing aborts a dispatched
        // `spawn_blocking` chunk already in flight. Ending the wrong
        // run here (the bug `finish()` had) would silently re-enable
        // Cache delete/Prune while the replacement run is still
        // writing - exactly what T100 exists to prevent. A stale
        // completion changes nothing and starts nothing: no embedding
        // phase, no `task_handle` touched, nothing user-facing.
        if !self.cache_activity.is_current_indexing_run(run) {
            diagnostic(&format!(
                "stale ThumbnailCacheFinished for run {run} dropped: cache_activity is no \
                 longer that run"
            ));
            return Task::none();
        }

        // T069: the cache-could-not-be-opened case is distinguished from
        // "nothing to index" (both used to collapse into the same empty
        // `vec![]`) by surfacing it here, then treating `ret` as empty
        // for everything below - the same effect the silent version had
        // on the embedding-skip decision just below, now with the user
        // actually told why.
        let ret = match ret {
            Ok(ret) => ret,
            Err(err) => {
                self.push_error_toast(t("toast.indexing_unavailable.title"), err);
                vec![]
            }
        };

        let errors: Vec<_> = ret.iter().filter(|x| x.1.is_err()).collect();
        if !errors.is_empty() {
            let detail = errors
                .iter()
                .map(|x| format!("{:?}", x.1))
                .collect::<Vec<_>>()
                .join(", ");
            self.push_error_toast(t("toast.cache_error.title"), detail);
        }

        // T110 (review 209 round 3, R13): `set_dir_path_thumbnail_path_map`
        // now asks again, right there, for what should actually be on
        // screen - its own `Task` is folded into whichever of this
        // function's two endings actually runs below, rather than being
        // dropped on the floor (a dropped `Task` never runs at all).
        let mut gallery_task = Task::none();

        if let Some(dir_node) = &self.dir_node {
            match cache_storage_path() {
                Ok(cache_path) => {
                    let image_cache_reader =
                        ImageCacheReader::onetime(DbLocation::Custom(cache_path.clone()));
                    let video_cache_reader =
                        VideoCacheReader::onetime(DbLocation::Custom(cache_path));

                    match (image_cache_reader, video_cache_reader) {
                        (Ok(image_cache_reader), Ok(video_cache_reader)) => {
                            gallery_task = self
                                .gallery
                                .set_dir_path_thumbnail_path_map(
                                    dir_path_thumbnail_path_map(
                                        dir_node,
                                        &image_cache_reader,
                                        &video_cache_reader,
                                    ),
                                    self.settings.thumbnail_size,
                                    self.window_scale_factor,
                                )
                                .map(Message::GalleryMessage);

                            // RFC 047 S1.4/S3.4: this used to pass
                            // `self.gallery.embedding_cached()` straight
                            // through here - a file-count check with no
                            // relation to whether embedding ever ran -
                            // which is exactly why the button used to
                            // ungrey ~35 lines before the embedding task
                            // below is even spawned. Explicit `false`:
                            // embedding has not started yet at this
                            // point, let alone completed. The only place
                            // that may set this `true` is
                            // `handle_embedding_cache_finished`, once the
                            // embedding phase has actually completed.
                            self.header.set_similar_pairs_available(false);
                        }
                        (Err(err), _) => {
                            self.push_error_toast(
                                t("toast.cache_reload_failed.title"),
                                format!(
                                    "{}: {err}",
                                    t("toast.cache_reload_failed.image_reader.body")
                                ),
                            );
                        }
                        (_, Err(err)) => {
                            self.push_error_toast(
                                t("toast.cache_reload_failed.title"),
                                format!(
                                    "{}: {err}",
                                    t("toast.cache_reload_failed.video_reader.body")
                                ),
                            );
                        }
                    }
                }
                Err(err) => {
                    self.push_error_toast(
                        t("toast.cache_reload_failed.title"),
                        format!(
                            "{}: {err}",
                            t("toast.cache_reload_failed.storage_path.body")
                        ),
                    );
                }
            }
        }

        if clip::model().ready().unwrap_or(false) && !ret.is_empty() {
            let ffmpeg_toolchain = self.ffmpeg_authority.toolchain().cloned();
            // Task 088: the thumbnail phase's own cancel flag (set in
            // `handle_cache_require`, cleared in
            // `handle_embedding_cache_finished`) persists across both
            // phases of one indexing run - reusing it here, rather than
            // creating a second one, is what lets `abort_indexing`'s
            // single `flag.store(true, ...)` reach a subprocess already
            // running in *this* phase too.
            let cancel_flag = self
                .cancel_flag
                .clone()
                .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
            let (task, handle) = Task::perform(
                async move {
                    image_embedding(
                        ret.into_iter().map(|x| x.0).collect(),
                        ffmpeg_toolchain,
                        cancel_flag,
                    )
                    .await
                    .map_err(|err| format!("{}: {err}", t("toast.embedding_error.body")))
                },
                move |result| Message::EmbeddingCacheFinished(result, run),
            )
            .abortable();
            self.task_handle = Some(handle);
            Task::batch([task, gallery_task])
        } else {
            self.task_handle = None;
            self.cache_activity.finish_indexing(run).expect(
                "is_current_indexing_run(run) was confirmed true above, and nothing \
                 synchronous in between could have changed cache_activity",
            );
            self.sync_aside_processing();
            Task::batch([
                self.run_finished_reload(),
                self.start_pending_indexing(),
                gallery_task,
            ])
        }
    }

    pub(super) fn handle_embedding_cache_finished(
        &mut self,
        result: Result<EmbeddingRunReport, String>,
        run: u64,
    ) -> Task<Message> {
        // Review 201 R1: same reasoning as `handle_thumbnail_cache_finished`
        // - this run may already have been replaced by the time its
        // embedding phase finishes. Checked *before* touching
        // `task_handle`/`cancel_flag`/`embedding_completed` at all: a
        // stale completion must change nothing belonging to the
        // current run.
        if !self.cache_activity.is_current_indexing_run(run) {
            diagnostic(&format!(
                "stale EmbeddingCacheFinished for run {run} dropped: cache_activity is no \
                 longer that run"
            ));
            return Task::none();
        }

        match result {
            Ok(report) if report.has_warnings() => {
                self.push_warning_toast(
                    t("toast.indexed_with_warnings.title"),
                    embedding_report_summary(&report),
                );
            }
            Ok(_) => (),
            Err(err) => {
                self.push_error_toast(t("toast.embedding_error.title"), err);
            }
        }

        self.task_handle = None;
        self.cancel_flag = None;
        // Reaching this handler at all means the embedding `Task` was
        // never aborted (RFC 047 S7.1): `Handle::abort` drops the future
        // without ever delivering its completion message, confirmed
        // against `iced_runtime`'s own `Abortable`-based implementation.
        // So "this handler ran" already *is* "embedding completed, not
        // merely started" - no separate cancelled/not-cancelled check is
        // needed here.
        self.embedding_completed = true;
        self.cache_activity.finish_indexing(run).expect(
            "is_current_indexing_run(run) was confirmed true above, and nothing synchronous \
             in between could have changed cache_activity",
        );
        self.sync_aside_processing();
        self.header.set_similar_pairs_available(
            self.embedding_completed && self.gallery.has_a_folder_with_two_files(),
        );

        Task::batch([self.run_finished_reload(), self.start_pending_indexing()])
    }

    pub(super) fn handle_cache_page_message(
        &mut self,
        message: cache_page::message::Message,
    ) -> Task<Message> {
        let task = self
            .cache_page
            .update(message.clone())
            .map(Message::CachePageMessage);

        match message {
            cache_page::message::Message::Event(event) => match event {
                cache_page::message::Event::CacheRequest(path) => {
                    Task::batch([task, self.on_cache_page_request(path)])
                }
                cache_page::message::Event::ClearRequest(dir) => {
                    Task::batch([task, clear_dir_task(dir)])
                }
                cache_page::message::Event::PruneRequest(max_bytes) => {
                    // T100 (handoff §6.4): the state guards the action,
                    // not only the button - a request that arrives
                    // anyway (the button is disabled unless `Idle`,
                    // handoff §6.2) is refused here too, the same as a
                    // delete's own re-check at Confirm.
                    match self.cache_activity.begin_pruning() {
                        Ok(()) => {
                            // T105 rework (review 206 R3): `begin_
                            // pruning` just above is what actually
                            // disables Prune (`cache_page/view.rs`'s
                            // own `prune_enabled` reads `idle`, derived
                            // from `CacheActivity` every frame) - a
                            // replacement. The architect decided the
                            // successor: the *Target* field.
                            Task::batch([
                                task,
                                prune_task(max_bytes),
                                focus(cache_page::CachePage::PRUNE_TARGET_INPUT_ID),
                            ])
                        }
                        Err(ActivityRefused) => {
                            self.push_cache_activity_refused_toast(
                                "toast.cache_prune_refused.title",
                                "toast.cache_prune_refused.body",
                            );
                            task
                        }
                    }
                }
                cache_page::message::Event::StopRequest => {
                    // Review 161 #1: `abort_indexing` alone leaves the
                    // activity stuck `Indexing` forever, because an
                    // aborted task's completion message never arrives
                    // to finish it for us (confirmed via
                    // `iced_runtime`'s `Abortable` semantics, same
                    // reasoning as `embedding_completed`). Its other
                    // two callers (`on_dir_changed`,
                    // `on_cache_page_request`) immediately start a new
                    // run right after, so returning to `Idle` belongs
                    // here, not inside the shared helper.
                    //
                    // Review 201 R1: ends `Indexing` only, via
                    // `finish_indexing` - never any other activity.
                    // `abort_indexing` touches only `task_handle`/
                    // `cancel_flag`/`embedding_completed`, so the run
                    // read just above is still current when
                    // `finish_indexing` runs a line later.
                    self.abort_indexing();
                    match self.cache_activity.current_indexing_run() {
                        Some(run) => {
                            self.cache_activity.finish_indexing(run).expect(
                                "current_indexing_run() just confirmed this run is current",
                            );
                        }
                        None => {
                            // Stop is only ever shown while Indexing
                            // (the Cache page's own guard) - reaching
                            // here otherwise means nothing is running
                            // to stop. Nothing to end, and definitely
                            // not some other activity's state.
                            diagnostic(
                                "StopRequest received while cache_activity was not Indexing - \
                                 nothing to stop",
                            );
                        }
                    }
                    self.sync_aside_processing();
                    let reload = self.run_finished_reload();
                    let pending = self.start_pending_indexing();
                    // T105 rework (review 206 R3): `finish_indexing`
                    // above is what disables this row's own Stop
                    // control - the whole "caching... + Stop" column
                    // is replaced by a plain timestamp text
                    // (`cache_page/view.rs`'s `cached_at_col`), so the
                    // control does not merely disable, it vanishes - a
                    // replacement. The architect decided the
                    // successor: the *Filter by path* field, never
                    // the row's own *Clear* (handoff §10's rule,
                    // restated by review 206 R3: never a successor
                    // that deletes).
                    Task::batch([
                        task,
                        reload,
                        pending,
                        focus(cache_page::CachePage::FILTER_INPUT_ID),
                    ])
                }
            },
            cache_page::message::Message::Internal(_) => task,
        }
    }

    pub(super) fn handle_cache_clear_finished(
        &mut self,
        result: Result<usize, String>,
    ) -> Task<Message> {
        if let Err(err) = result {
            self.push_error_toast(t("toast.cache_clear_failed.title"), err);
        }
        // Reload so partial deletions are shown truthfully.
        self.cache_page.load_task().map(Message::CachePageMessage)
    }

    pub(super) fn handle_cache_prune_finished(
        &mut self,
        result: Result<arama_cache::CachePruneReport, String>,
    ) -> Task<Message> {
        match result {
            Ok(report) => {
                self.cache_page.prune_finished(Some(report));
                if report.target_reached {
                    self.push_success_toast(
                        t("toast.cache_prune_complete.title"),
                        cache_prune_complete_body(
                            report.removed_entries,
                            &human_size(report.after.total_bytes),
                        ),
                    );
                } else {
                    self.push_warning_toast(
                        t("toast.cache_prune_partial.title"),
                        cache_prune_partial_body(
                            report.removed_entries,
                            &human_size(report.unreclaimable_bytes),
                        ),
                    );
                }
            }
            Err(err) => {
                self.cache_page.prune_finished(None);
                self.push_error_toast(t("toast.cache_prune_failed.title"), err);
            }
        }
        // T100 (handoff §6.3): a failed prune also returns to `Idle` and
        // starts whatever indexing request was deferred while it ran -
        // both endings of the prune reach this handler, so one place
        // covers both (§7's deferral tests cover the delete side of the
        // same pair; this is its prune counterpart).
        //
        // Review 201 R1: `finish_pruning` (typed ending) rather than
        // the old one-size-fits-all `finish()` - guaranteed to succeed
        // here, since `prune_task` only ever runs after `begin_pruning`
        // put this in `Pruning`, and nothing else can end `Pruning`
        // before this handler does.
        self.cache_activity.finish_pruning().expect(
            "prune_task only runs after begin_pruning succeeded, and nothing else can end \
             Pruning before this handler",
        );
        let reload = self.cache_page.load_task().map(Message::CachePageMessage);
        // T110 (review 209 round 3, R13): Prune removes cache entries,
        // not files from the gallery's own map - a thumbnail path the
        // gallery already knows about can still have just lost the
        // cache file it pointed at, so every currently-shown preview
        // needs a freshness check, and the gallery needs asking again
        // for what should be on screen (`recheck_cache: true`).
        let gallery_task = self
            .gallery
            .refresh_visible(true, self.settings.thumbnail_size, self.window_scale_factor)
            .map(Message::GalleryMessage);
        // T105 rework (review 206 round 2, R7): round 2's own first
        // attempt at this re-issued `focus(PRUNE_TARGET_INPUT_ID)` from
        // this handler - that was the wrong fix (review 206, round 2
        // verdict): it yanks focus back to Target on *every* prune
        // completion, even from a user who has since moved on, which is
        // exactly what the notes promise will not happen ("Focus stays
        // where you leave it").
        //
        // The real cause is a bug in snora-interaction itself (not
        // arama's - see `arama_ui_main::core::focus`'s own doc comment for the full
        // explanation and the snora team's confirmation): a disabled
        // control is skipped entirely by `Control::operate`, so the
        // `focus(PRUNE_TARGET_INPUT_ID)` issued from `Event::
        // PruneRequest` above (queued while Prune was still disabled)
        // never visited Prune to unfocus it - its own leftover
        // `is_focused` from before the press survives until some other
        // event clears it, which does not reliably happen before a fast
        // prune re-enables Prune again right here.
        //
        // The fix: clear *Prune's own* stale focus by its id, once -
        // right here, where `finish_pruning` (just above) has already
        // committed, so this is always applied to a view that already
        // reflects Prune's true, settled state: still disabled (nothing
        // to unfocus) or freshly re-enabled (and then visited, and
        // explicitly unfocused, by this very operation). Wherever focus
        // actually is - Target, from the press above, or wherever the
        // user has since gone - is left completely untouched. Removable
        // once a snora release ships the fix (the snora team has
        // confirmed and endorsed this workaround in the meantime; the
        // release notes will say which release, to be named here once
        // known).
        let unfocus_prune = unfocus_stale(cache_page::CachePage::PRUNE_BUTTON_ID);
        Task::batch([
            reload,
            self.start_pending_indexing(),
            unfocus_prune,
            gallery_task,
        ])
    }

    /// Task 039: the confirm dialog is already closed by the time this
    /// runs (`handle_confirm_dialog_message`) - this only reports the
    /// outcome. Unlike clear/prune, nothing here reloads the Cache page
    /// or the Explorer gallery.
    pub(super) fn handle_cache_delete_finished(
        &mut self,
        result: Result<(), String>,
    ) -> Task<Message> {
        match result {
            Ok(()) => self.push_success_toast(
                t("toast.cache_delete_complete.title"),
                t("toast.cache_delete_complete.body"),
            ),
            Err(err) => self.push_error_toast(t("toast.cache_delete_failed.title"), err),
        }
        // T100 (handoff §6.3/§14): a failed delete also returns to
        // `Idle` and starts whatever indexing request was deferred
        // while it ran (§7's deferral tests cover both endings).
        //
        // Review 201 R1: `finish_deleting` (typed ending) - guaranteed
        // to succeed here, since `delete_cache_task` only ever runs
        // after `begin_deleting` put this in `Deleting`, and nothing
        // else can end `Deleting` before this handler does.
        self.cache_activity.finish_deleting().expect(
            "delete_cache_task only runs after begin_deleting succeeded, and nothing else can \
             end Deleting before this handler",
        );
        // T089 (RFC 048 §4): the Settings → File system tab's disk-space
        // figure and "Cache delete" enablement are read from state now,
        // not recomputed in `view()` on every redraw - this is one of
        // three refresh points (the tab's own `TabSelect`, and arriving
        // at the Settings page via `handle_nav_to`, review 191, are the
        // other two), regardless of whether the delete succeeded, since
        // either outcome can change what is on disk.
        let refresh = Task::done(Message::SettingsDialogMessage(
            settings_dialog::message::Message::RefreshFileSystemInfo,
        ));
        Task::batch([refresh, self.start_pending_indexing()])
    }

    /// Switch to a new directory from the Explorer: update settings, rebuild
    /// the dir-node, reset gallery filter, abort any in-flight task, and start
    /// the cache pipeline.
    pub(super) fn on_dir_changed(&mut self, path: PathBuf, task: Task<Message>) -> Task<Message> {
        self.settings.root_dir_path = path.to_string_lossy().to_string();
        self.save_settings();

        // Keep the header path input in sync regardless of how navigation
        // was triggered (header submit, file-picker, or aside tree click).
        self.header.set_path(&path.to_string_lossy());

        // The aside tree is folder-only UI state; cache/gallery indexing needs
        // a separate media-extension-aware scan.
        let dir_node = build_dir_node(&path, &self.settings);

        let dir_node_count = dir_node.count();
        self.footer
            .update_count(dir_node_count.files, dir_node_count.dirs);

        self.dir_node = Some(dir_node);

        // Reset the gallery search filter for the new directory.
        self.gallery.clear_filter();

        // Abort any running indexing task: the user switched directories,
        // so the old result is no longer wanted (RFC 047 S1: both the
        // thumbnail and embedding phases must stop, not only embedding).
        self.abort_indexing();
        // T100 (handoff §6.2/§10): Explorer navigation is never refused -
        // everything above already happened unconditionally. Only
        // *indexing* the new folder can wait, while `Pruning`/`Deleting`
        // is in progress.
        let indexing_task = self.begin_or_defer_indexing_reuse(path);
        Task::batch([indexing_task, task])
    }

    /// Handle a Cache-page request to index `path`: validate, abort any
    /// in-flight task, and start the pipeline with an explicit target -
    /// without touching the Explorer's selection. Disabled on the Cache
    /// page itself while `Pruning`/`Deleting` (handoff §6.2), but the
    /// state guards the action too (handoff §6.4/§10) in case the
    /// message arrives anyway: it defers like every other indexing
    /// start, rather than being dropped.
    fn on_cache_page_request(&mut self, path: PathBuf) -> Task<Message> {
        if !path.is_dir() {
            self.push_error_toast(
                t("toast.invalid_directory.title"),
                format!("{}: {}", t("toast.invalid_directory.body"), path.display()),
            );
            return Task::none();
        }

        // Single-task rule: a new run replaces any in-flight one.
        self.abort_indexing();
        self.begin_or_defer_indexing_explicit(path)
    }

    /// T100 (handoff §6.3): shared by Explorer folder selection and a
    /// Settings change (`begin_or_defer_indexing_from_settings`) - both
    /// already did everything else unconditionally (the folder is shown,
    /// the setting is saved) before reaching here. `Idle`/`Indexing`
    /// start at once via `CacheRequire(None)`, which re-derives the node
    /// from `self.dir_node` - already rebuilt by the caller, so this
    /// never walks the directory tree a second time.
    /// `Pruning`/`Deleting` defer it instead of refusing it.
    pub(super) fn begin_or_defer_indexing_reuse(&mut self, path: PathBuf) -> Task<Message> {
        match self.begin_indexing(path.clone()) {
            Ok(run) => {
                // Mark the run on the Cache page (RFC 004 ⏳ indicator).
                self.cache_page.run_started(path);
                self.sync_aside_processing();
                Task::done(Message::CacheRequire { target: None, run })
            }
            Err(ActivityRefused) => {
                self.pending_indexing = Some(PendingIndexing::ReuseDirNode);
                Task::none()
            }
        }
    }

    /// T100 (handoff §6.3): the Cache-page counterpart of
    /// `begin_or_defer_indexing_reuse` - `path` is an explicit directory
    /// independent of the Explorer's own selection, so it is rebuilt
    /// fresh (the same `CacheRequire(Some(node))` shape this request
    /// always used) rather than relying on `self.dir_node`.
    fn begin_or_defer_indexing_explicit(&mut self, path: PathBuf) -> Task<Message> {
        match self.begin_indexing(path.clone()) {
            Ok(run) => {
                self.cache_page.run_started(path.clone());
                self.sync_aside_processing();
                let node = build_dir_node(&path, &self.settings);
                Task::done(Message::CacheRequire {
                    target: Some(node),
                    run,
                })
            }
            Err(ActivityRefused) => {
                self.pending_indexing = Some(PendingIndexing::ExplicitPath(path));
                Task::none()
            }
        }
    }

    /// T100 (handoff §6.3): called whenever `cache_activity` has just
    /// returned to `Idle` - starts the one deferred indexing request, if
    /// any ("the latest folder selected wins", §10: never a queue of
    /// more than one request).
    pub(super) fn start_pending_indexing(&mut self) -> Task<Message> {
        match self.pending_indexing.take() {
            None => Task::none(),
            Some(PendingIndexing::ReuseDirNode) => {
                let path = PathBuf::from(&self.settings.root_dir_path);
                self.begin_or_defer_indexing_reuse(path)
            }
            Some(PendingIndexing::ExplicitPath(path)) => {
                self.begin_or_defer_indexing_explicit(path)
            }
        }
    }

    /// T100 (handoff §2/§6.3): shared by `TargetMediaTypeChanged` and
    /// `SubDirDepthLimitChanged` - the bug this task fixes was that the
    /// Settings path called the old `processing_on()` directly, never
    /// going through the shared transition (`run_started` was never
    /// called, so the Cache page's own bookkeeping fell out of step with
    /// what was actually running). Both now go through
    /// `begin_or_defer_indexing_reuse`, the exact same transition
    /// Explorer folder selection uses - except a run already in flight
    /// is never restarted here (non-scope §5/known risk §14: a
    /// mid-run Settings change does not restart the run already in
    /// flight; unchanged by this task).
    pub(super) fn begin_or_defer_indexing_from_settings(&mut self) -> Task<Message> {
        if matches!(self.cache_activity, CacheActivity::Indexing { .. }) {
            return Task::none();
        }
        let path = PathBuf::from(&self.settings.root_dir_path);
        self.begin_or_defer_indexing_reuse(path)
    }

    /// RFC 047 S1/S3.2/S3.4: stop whichever indexing phase (thumbnail or
    /// embedding) is currently in flight, shared by Stop and by a
    /// directory switch. Aborts the `Task` (stops the next unit of work
    /// it would start) *and* signals `cancel_flag` (stops the thumbnail
    /// loop's own next chunk dispatch - see that loop's comment for why
    /// both are needed). Also clears `embedding_completed` immediately,
    /// rather than waiting for a cache-finished handler that a Stop may
    /// prevent from ever running: the button must grey out the moment a
    /// run is known to be incomplete, not some indeterminate time later.
    fn abort_indexing(&mut self) {
        if let Some(handle) = self.task_handle.take() {
            handle.abort();
        }
        if let Some(flag) = self.cancel_flag.take() {
            flag.store(true, Ordering::Relaxed);
        }
        self.embedding_completed = false;
        self.header.set_similar_pairs_available(false);
    }

    /// At the end of an indexing run: reload the Cache page table when
    /// it has been visited at least once. T100: the ⏳ marker itself is
    /// now derived straight from `App::cache_activity` (passed into
    /// `CachePage::view`), not a flag this page clears - there is
    /// nothing left to clear here.
    pub(super) fn run_finished_reload(&mut self) -> Task<Message> {
        if self.cache_page.is_loaded() {
            self.cache_page.load_task().map(Message::CachePageMessage)
        } else {
            Task::none()
        }
    }
}

/// Build a `DirNode` for `path` using the current media-type and depth
/// settings. Extracted to remove duplication between `on_dir_changed` and
/// `on_cache_page_request`.
fn build_dir_node(path: &Path, settings: &arama_env::Settings) -> DirNode {
    let mut extension_allowlist: Vec<&str> = vec![];
    if settings.target_media_type.include_image {
        extension_allowlist.extend(IMAGE_EXTENSION_ALLOWLIST);
    }
    if settings.target_media_type.include_video {
        extension_allowlist.extend(VIDEO_EXTENSION_ALLOWLIST);
    }

    let recurse = if 0 < settings.sub_dir_depth_limit {
        Recurse::Depth(settings.sub_dir_depth_limit as usize)
    } else {
        Recurse::None
    };

    let scanner = Swdir::new().root_path(path.to_path_buf()).recurse(recurse);
    let scanner = match FilterRule::extension_allowlist(extension_allowlist.iter().copied()) {
        Ok(filter) => scanner.filter(filter),
        Err(err) => {
            diagnostic(&format!("failed to set extension allowlist: {err}"));
            scanner
        }
    };

    scanner.walk().into_tree()
}

/// Async per-directory clear across both cache namespaces.
pub(super) fn clear_dir_task(dir: PathBuf) -> Task<Message> {
    Task::perform(
        async move {
            let location =
                arama_cache::DbLocation::Custom(cache_storage_path().map_err(|e| e.to_string())?);
            let removed_images = ImageCacheWriter::onetime(location.clone())
                .map_err(|e| e.to_string())?
                .delete_in_dir(&dir)
                .map_err(|e| e.to_string())?;
            let removed_videos = arama_cache::VideoCacheWriter::onetime(location, None, None)
                .map_err(|e| e.to_string())?
                .delete_in_dir(&dir)
                .map_err(|e| e.to_string())?;
            Ok(removed_images + removed_videos)
        },
        Message::CacheClearFinished,
    )
}

pub(super) fn prune_task(max_bytes: u64) -> Task<Message> {
    Task::perform(
        async move {
            let location =
                arama_cache::DbLocation::Custom(cache_storage_path().map_err(|e| e.to_string())?);
            let thumbnail_dir = cache_thumbnail_dir_path().map_err(|e| e.to_string())?;
            CacheMaintenance::onetime(location, Some(thumbnail_dir))
                .map_err(|e| e.to_string())?
                .prune(CachePruneRequest { max_bytes })
                .map_err(|e| e.to_string())
        },
        Message::CachePruneFinished,
    )
}

/// Task 039: deletes the cache directory's *contents*, not the directory
/// itself - the directory must still exist afterwards (audit finding 4),
/// and re-indexing recreates whatever it needs inside it. Every entry is
/// attempted even if an earlier one fails, so one locked file (Windows,
/// most likely) does not leave the rest of a stale cache behind; the
/// first failure is what reaches the user as the outcome toast, and
/// every failure is also recorded via `arama_env::diagnostic` so a
/// Windows release build (Task 037) does not lose the detail silently.
pub(super) fn delete_cache_task() -> Task<Message> {
    Task::perform(
        async move {
            let path = cache_dir().map_err(|e| e.to_string())?;
            delete_dir_contents(&path)
        },
        Message::CacheDeleteFinished,
    )
}

/// The pure half of [`delete_cache_task`] - same seam this project uses
/// elsewhere (e.g. `env/src/dir.rs`'s `local_dir_with_override`): the
/// real caller resolves `cache_dir()` and calls this with the result,
/// tests supply an arbitrary temp directory directly.
fn delete_dir_contents(path: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(path).map_err(|e| e.to_string())?;
    let mut first_err: Option<String> = None;
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                diagnostic(&format!("failed to read cache directory entry: {err}"));
                first_err.get_or_insert_with(|| err.to_string());
                continue;
            }
        };
        let entry_path = entry.path();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let result = if is_dir {
            std::fs::remove_dir_all(&entry_path)
        } else {
            std::fs::remove_file(&entry_path)
        };
        if let Err(err) = result {
            diagnostic(&format!(
                "failed to remove cache entry {}: {err}",
                entry_path.display()
            ));
            first_err.get_or_insert_with(|| err.to_string());
        }
    }
    first_err.map_or(Ok(()), Err)
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while 1024.0 <= value && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

fn cache_prune_complete_body(removed_entries: usize, after_size: &str) -> String {
    t_with(
        "toast.cache_prune_complete.body",
        &[
            ("{count}", &removed_entries.to_string()),
            ("{size}", after_size),
        ],
    )
}

fn cache_prune_partial_body(removed_entries: usize, unreclaimable_size: &str) -> String {
    t_with(
        "toast.cache_prune_partial.body",
        &[
            ("{count}", &removed_entries.to_string()),
            ("{size}", unreclaimable_size),
        ],
    )
}

fn embedding_report_summary(report: &EmbeddingRunReport) -> String {
    let mut parts = Vec::new();
    if !report.skipped.is_empty() {
        parts.push(format!(
            "{} {}",
            report.skipped.len(),
            t("cache.summary_report.files_skipped")
        ));
    }
    if !report.cache_write_failures.is_empty() {
        parts.push(format!(
            "{} {}",
            report.cache_write_failures.len(),
            t("cache.summary_report.cache_writes_failed")
        ));
    }
    if parts.is_empty() {
        format!(
            "{} {}",
            report.processed,
            t("cache.summary_report.files_indexed")
        )
    } else {
        parts.join(", ")
    }
}

fn dir_path_thumbnail_path_map(
    dir_node: &DirNode,
    image_cache_reader: &ImageCacheReader,
    video_cache_reader: &VideoCacheReader,
) -> BTreeMap<PathBuf, BTreeMap<String, String>> {
    let mut map = BTreeMap::new();

    for path in &dir_node.files {
        let thumbnail_path = if VIDEO_EXTENSION_ALLOWLIST.contains(
            &path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
                .as_str(),
        ) {
            match video_cache_reader.lookup(path) {
                Ok(LookupResult::Hit(x)) => x
                    .thumbnail_path
                    .map(PathBuf::from)
                    .unwrap_or_else(|| path.to_path_buf()),
                _ => path.to_path_buf(),
            }
        } else {
            match image_cache_reader.lookup(path) {
                Ok(LookupResult::Hit(x)) => x
                    .thumbnail_path
                    .map(PathBuf::from)
                    .unwrap_or_else(|| path.to_path_buf()),
                _ => path.to_path_buf(),
            }
        };

        let key = path
            .canonicalize()
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_string();
        map.insert(key, thumbnail_path.to_string_lossy().to_string());
    }

    let mut ret = BTreeMap::default();
    ret.insert(dir_node.path.to_owned(), map);

    for dir_node in &dir_node.sub_dirs {
        ret.extend(dir_path_thumbnail_path_map(
            dir_node,
            image_cache_reader,
            video_cache_reader,
        ));
    }

    ret
}

#[cfg(test)]
mod prune_completion_leaves_only_the_target_field_focused;
#[cfg(test)]
mod prune_focuses_target_field;
#[cfg(test)]
mod stop_focuses_filter_field;
#[cfg(test)]
mod tests;
