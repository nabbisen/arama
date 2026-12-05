use std::{path::PathBuf, sync::Arc};

use arama_sidecar::media::video::video_engine::discovery::{
    FfmpegDiscoveryEvent, FfmpegDiscoveryTicket,
};
use arama_ui_layout::{aside, footer, header};
use arama_ui_main::views::{cache_page, gallery, setup};
use arama_ui_widgets::{
    context_menu,
    dialog::{confirm_dialog, media_focus_dialog, settings_dialog, similar_pairs_dialog},
};
use iced::Point;
use snora::ToastAttention;

use super::NavPage;

/// T069: named so the `Message` variant and `run_thumbnail_phase`'s own
/// return type (`app/src/core/update/cache.rs`) stay exactly in sync
/// without clippy's `type_complexity` lint on the nested
/// `Result<Vec<(_, _)>, _>` at either site. `Err` means the cache could
/// not even be opened for writing - distinguished from an empty
/// `Ok(vec![])` ("nothing to index"), which the two used to collapse
/// into indistinguishably.
pub type ThumbnailPhaseResult = Result<Vec<(PathBuf, Arc<arama_cache::Result<()>>)>, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FfmpegRequestIntent {
    Startup,
    Recheck,
    Selection,
    ClearToAuto,
}

#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone)]
pub enum Message {
    NavTo(NavPage),
    /// Start the indexing pipeline. `target: None` targets the
    /// Explorer's current directory; `Some` targets an explicit
    /// directory tree (Cache page requests).
    ///
    /// Review 201 R5: `run` is the run identity `App::begin_indexing`
    /// assigned to the start that queued this message - built into
    /// the message itself by every start path
    /// (`begin_or_defer_indexing_reuse`/`begin_or_defer_indexing_explicit`
    /// in `app/src/core/update/cache.rs`, and the startup path in
    /// `App::new`, which has no `begin_indexing` call to assign one
    /// and so uses run `0` directly - nothing else can be running
    /// this early in startup). `handle_cache_require` checks this
    /// against `is_current_indexing_run` *before* touching any
    /// state: every start path returns `Task::done(Message::
    /// CacheRequire { .. })`, a separate, later message the runtime
    /// can reorder relative to other messages, so a message whose
    /// run has since been replaced (two quick folder selections,
    /// each queuing one of these before either is handled) must
    /// start nothing, rather than being misattributed to whichever
    /// run happens to be current when it is finally handled. An
    /// earlier version of this field did not exist at all -
    /// `handle_cache_require` read the run back off
    /// `self.cache_activity`, under the false assumption every
    /// caller reached it "synchronously, right after
    /// `begin_indexing`", which is not true of an async message.
    CacheRequire {
        target: Option<swdir::DirNode>,
        run: u64,
    },
    CachePageMessage(cache_page::message::Message),
    /// Async per-row cache clear finished: removed count or error.
    CacheClearFinished(Result<usize, String>),
    /// Async cache prune finished: report or error.
    CachePruneFinished(Result<arama_cache::CachePruneReport, String>),
    /// Review 201 R1: `u64` is the run identity `App::begin_indexing`
    /// assigned when this run started (`CacheActivity::Indexing`'s own
    /// field) - carried through so the handler can tell a completion
    /// belonging to this run apart from one whose run has since been
    /// replaced (RFC 047's single-task rule means an older run's
    /// completion can still be in flight when a newer one has already
    /// taken over).
    ThumbnailCacheFinished(ThumbnailPhaseResult, u64),
    EmbeddingCacheFinished(
        Result<arama_ai::pipeline::encode::image::embeddings::EmbeddingRunReport, String>,
        u64,
    ),
    SetupMessage(setup::message::Message),
    GalleryMessage(gallery::message::Message),
    HeaderMessage(header::message::Message),
    AsideMessage(aside::message::Message),
    FooterMessage(footer::message::Message),
    MediaFocusDialogMessage(media_focus_dialog::message::Message),
    SimilarPairsDialogMessage(similar_pairs_dialog::message::Message),
    SettingsDialogMessage(settings_dialog::message::Message),
    ConfirmDialogMessage(confirm_dialog::message::Message),
    /// Task 039: async cache-contents delete finished, or the error from
    /// the first entry that failed to remove.
    CacheDeleteFinished(Result<(), String>),
    FfmpegDiscoveryEvent {
        epoch: u64,
        ticket: FfmpegDiscoveryTicket,
        event: Option<FfmpegDiscoveryEvent>,
    },
    FfmpegDirectoryPicked {
        picker_epoch: u64,
        directory: Option<PathBuf>,
    },
    ContextMenuMessage(context_menu::message::Message),
    ToggleAside,
    DialogClose,
    CloseMenus,
    ToastDismiss(u64),
    ToastSweep,
    /// T070 (snora 0.52 -> 0.57, RFC-113/RFC-120): the reader's pointer or
    /// keyboard focus reached or left a toast - forwarded to
    /// `self.holds.attend(...)`, which is what makes a toast wait while
    /// someone is still reading it instead of expiring mid-sentence.
    ToastAttention(u64, ToastAttention),
    /// RFC 047 S6 / review 161 #3: a non-capturing subscription tick
    /// (`subscription()`) - it carries no state itself, since
    /// `Subscription::map`'s closure must not capture anything.
    /// `handle_similar_pairs_progress_tick` reads the live
    /// `ScanControl` snapshot and forwards it into the dialog, the same
    /// pattern `ToastSweep` already uses for reading `self.toasts`
    /// inside `update` rather than inside the subscription closure.
    SimilarPairsProgressTick,
    CursorMove(Point),
    /// RFC 054 §3.1: every key press, routed through `update::keyboard::route_key`
    /// to `snora::keyboard::traverse` (Tab/Shift+Tab) or `focus_zone`
    /// (F6/Shift+F6) in `update` (Escape is not routed here - snora's own
    /// engine has handled it since 0.55, via `on_close_modals`/
    /// `on_close_menus` in `view.rs`) - this variant carries the raw
    /// event rather than a pre-decided intent so arama installs exactly
    /// one keyboard subscription for everything this RFC adds.
    KeyPressed(iced::keyboard::Key, iced::keyboard::Modifiers),
    /// The keyboard subscription's fallback for events this RFC does not
    /// use (`KeyReleased`, `ModifiersChanged`) - `Subscription::map`
    /// requires producing a `Message` for every event on the stream, and
    /// reusing an unrelated variant for "nothing happened" would be
    /// misleading at every call site that matches on it.
    NoOp,
}
