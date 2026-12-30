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

use super::NavPage;

/// T087 (RFC 054 §3.5, handoff §6.2-§6.5): which of the four collections
/// (if any) currently holds focus, found by
/// `update::keyboard::find_focused_collection` (an `Operation` over the
/// live tree, by each collection's own roving-focus id) before an arrow
/// key is routed anywhere. `snora::Control` has no `on_key` of its own
/// (see `aside/view.rs`'s doc comment) so this one check, rather than
/// one per collection, is what makes "no arrow handling that does not
/// check focus first" (handoff §10) true for all four at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FocusedCollection {
    Gallery,
    SimilarPairs,
    MediaStrip,
    Tree,
}

/// What `find_focused_collection` found: which collection (if any), the
/// width `GRID_WIDTH_SENSOR_ID` was last measured at (meaningful only
/// for `Gallery`, whose arrow math needs it), and the current gallery
/// item's own bounds (meaningful only to the Shift+F10/Menu
/// context-menu key, handoff §6.6) - every field read in the same
/// pass, so none of them is ever stale relative to another.
///
/// T087 rework (review 202 R2): `current_item_bounds` is the item's
/// **unscrolled** bounds - iced 0.14 only applies a scrollable's own
/// translation through `Operation::scrollable`, never through
/// `Operation::focusable` (`iced_widget-0.14.2/src/scrollable.rs:
/// 554-569`). `gallery_scroll_translation` is that translation, read
/// from the gallery's own scrollable (`Gallery::SCROLLABLE_ID`) in the
/// same pass - subtract it from `current_item_bounds` to get the
/// item's real, on-screen position (`handle_gallery_context_menu_key_
/// routed` does exactly that), the same way `Gallery::update`'s own
/// `scroll_current_into_view` already reads this scrollable.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct RoutingResult {
    pub(crate) focused: Option<FocusedCollection>,
    pub(crate) grid_width: Option<f32>,
    pub(crate) current_item_bounds: Option<iced::Rectangle>,
    pub(crate) gallery_scroll_translation: iced::Vector,
}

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
    /// T102 (snora 0.70 -> 0.74, RFC-148): the only message a toast ever
    /// sends now - published by its own × or, for a transient toast,
    /// by the stack itself once its own kept time runs out. `ToastSweep`
    /// and `ToastAttention` (arama's own hold-and-sweep wiring, replaced
    /// by the stack's own kept time in 0.70 and removed in 0.73) are
    /// gone.
    ToastDismiss(u64),
    /// RFC 047 S6 / review 161 #3: a non-capturing subscription tick
    /// (`subscription()`) - it carries no state itself, since
    /// `Subscription::map`'s closure must not capture anything.
    /// `handle_similar_pairs_progress_tick` reads the live
    /// `ScanControl` snapshot and forwards it into the dialog.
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
    /// T087 (handoff §6.2-§6.5): the result of asking the live tree
    /// which collection (if any) holds focus, carried back alongside the
    /// key that triggered the ask - `update::keyboard::handle_key_pressed`
    /// issues the `Operation`, `update::keyboard::handle_collection_key_routed`
    /// decides what the key means once it knows which collection it was for.
    CollectionKeyRouted(
        RoutingResult,
        iced::keyboard::Key,
        iced::keyboard::Modifiers,
    ),
    /// T087 (handoff §6.6): Shift+F10/Menu while the gallery's current
    /// item holds focus - `update::keyboard::handle_gallery_context_menu_key_routed`
    /// decides whether to actually open the menu (only when `RoutingResult::
    /// focused` is `Gallery`) and where (`current_item_bounds`).
    GalleryContextMenuKeyRouted(RoutingResult),
    /// Review 209 (R6, then R11): the window's real scale factor,
    /// read once the window actually exists (`Message::WindowOpened`'s
    /// own task) and again every time `iced::event::listen_with`
    /// reports `Event::Window(window::Event::Rescaled(_))` (the window
    /// moved to a different-DPI monitor, or the system scale setting
    /// changed). `media_preview::side_px` is what every `Fit::Cover`
    /// caller uses to turn a logical cell side and this factor into
    /// physical pixels - stored here so the gallery and dialogs that
    /// will eventually request `Fit::Cover` previews can read it
    /// without tracking it themselves.
    WindowScaleFactorChanged(f32),
    /// Review 209 (R11): `iced::window::open_events()` fired for a
    /// window that just opened - `update` answers with a `Task` that
    /// reads that window's real scale factor (`iced::window::
    /// scale_factor(id)`) and reports it back through
    /// `WindowScaleFactorChanged`. This replaces round 2's boot-time
    /// `window::latest()` query, which could run *before* the window
    /// existed (iced 0.14 does not guarantee the order) and fall back
    /// to `1.0` with nothing to ever correct it afterwards, since a
    /// scale factor that never changes produces no `Rescaled` event.
    /// Reacting to `Opened` instead has no such race: it is iced's own
    /// notification that the window - and therefore a real scale
    /// factor to ask for - now exists.
    WindowOpened(iced::window::Id),
    /// T110 (review 209 round 3, R13): `iced::event::listen_with`
    /// reported `Event::Window(window::Event::Resized(_))` - the one
    /// R13 trigger `WindowScaleFactorChanged`'s own `Rescaled` match
    /// never covers (confirmed by reading `iced_core-0.14.0/src/
    /// window/event.rs`: `Resized` and `Rescaled` are distinct
    /// variants). A window resize changes the gallery's and any open
    /// dialog's scrollable bounds with no passive signal at all when
    /// their content still fits - `update`'s handler re-measures both
    /// rather than reading the event's own reported size, the same
    /// reasoning `remeasure::task`'s own doc comment gives for asking
    /// the real tree instead of trusting a number carried on the
    /// message.
    WindowResized,
    /// The keyboard subscription's fallback for events this RFC does not
    /// use (`KeyReleased`, `ModifiersChanged`) - `Subscription::map`
    /// requires producing a `Message` for every event on the stream, and
    /// reusing an unrelated variant for "nothing happened" would be
    /// misleading at every call site that matches on it.
    NoOp,
}
