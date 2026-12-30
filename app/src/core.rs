use std::path::{Path, PathBuf};

use app_json_settings::{ConfigError, ConfigManager};
use arama_env::{
    IMAGE_EXTENSION_ALLOWLIST, Settings, VIDEO_EXTENSION_ALLOWLIST, diagnostic,
    target_media_type::TargetMediaType,
};
use arama_i18n::{set_locale, t, t_with};
use arama_sidecar::media::video::video_engine::{
    FfmpegToolchain, discovery::FfmpegDiscoveryRuntime,
};
use arama_ui_layout::{aside::Aside, footer::Footer, header::Header};
use arama_ui_main::views::{cache_page::CachePage, gallery::Gallery, setup::Setup};
use arama_ui_widgets::{context_menu::ContextMenu, dialog};
use iced::{Point, Task};
use snora::{Toast, ToastIntent};

mod data_locations;
mod message;
mod settings;
mod subscription;
mod update;
mod view;

use message::Message;
use swdir::{DirNode, FilterRule, Recurse, Swdir, WalkError};

/// Top-level navigation pages rendered in the body slot.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NavPage {
    Explorer,
    Cache,
    Settings,
}

/// T100 (RFC 055 §6 Q5, handoff T100): the one state for "what is
/// currently writing to `arama_env::cache_dir()`" - replaces
/// `App.processing`, `CachePage.active_run` and `CachePage.prune_busy`,
/// which used to be set in three separate places that had already
/// fallen out of step (the Settings-triggered start set the first but
/// never the second - see `App::begin_or_defer_indexing`'s own
/// comment). Every reader (the aside's processing indicator, the Cache
/// page's ⏳ row, the Settings page's Cache-delete/Prune buttons) gets a
/// value derived from this every frame, never a stored copy of its own
/// (module boundaries, handoff §11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CacheActivity {
    Idle,
    /// Review 201 R1: `run` is a monotonic identity assigned by
    /// `App::begin_indexing`, never reused - it is what lets a
    /// completion message (`ThumbnailCacheFinished`/
    /// `EmbeddingCacheFinished`) tell whether it belongs to *this* run
    /// or to an already-replaced one (RFC 047's single-task rule means
    /// an older run's completion can still be in flight when a newer
    /// one has already taken over). Without it, `finish()` used to end
    /// whichever run happened to be current when a stale completion
    /// arrived, silently re-enabling Cache delete/Prune mid-run - the
    /// exact bug this task exists to prevent, just shifted to a
    /// narrower race.
    Indexing {
        path: PathBuf,
        run: u64,
    },
    Pruning,
    Deleting,
}

/// T100 (handoff §6.3): a deferred indexing request - what to index,
/// and how to dispatch it once `cache_activity` returns to `Idle`.
/// `update::cache` is the only module that constructs or resolves one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PendingIndexing {
    /// Explorer folder selection or a Settings change: both already
    /// updated whatever they needed to before deferring (the Explorer
    /// selection rebuilds `dir_node` at once; a Settings change saves at
    /// once) - starting later is exactly `CacheRequire(None)`, the same
    /// dispatch the immediate (non-deferred) path uses, so the
    /// directory is never walked twice for one selection.
    ReuseDirNode,
    /// A Cache-page request for an explicit directory, independent of
    /// the Explorer's own selection - rebuilt from `path` when it
    /// starts, the same as the immediate (non-deferred) path does.
    ExplicitPath(PathBuf),
}

/// A transition the current state refuses. `#[must_use]` so a refusal
/// can never be silently dropped (handoff §6.1): every call site must
/// decide what the refusal means - refuse the user's request outright
/// (Confirm's and Prune's re-check, §6.4) or defer it (§6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(crate) struct ActivityRefused;

impl CacheActivity {
    pub(crate) fn is_idle(&self) -> bool {
        matches!(self, CacheActivity::Idle)
    }

    /// The directory the in-flight indexing run targets, when indexing
    /// is what is currently running - used for the Cache page's own
    /// per-row ⏳ indicator (handoff §14's first known risk).
    pub(crate) fn indexing_path(&self) -> Option<&Path> {
        match self {
            CacheActivity::Indexing { path, .. } => Some(path),
            CacheActivity::Idle | CacheActivity::Pruning | CacheActivity::Deleting => None,
        }
    }

    /// Review 201 R1: the run identity that is current right now, if
    /// `Indexing` - used both to thread a fresh completion message's
    /// `run` and to tell a stale one apart from the current run.
    pub(crate) fn current_indexing_run(&self) -> Option<u64> {
        match self {
            CacheActivity::Indexing { run, .. } => Some(*run),
            CacheActivity::Idle | CacheActivity::Pruning | CacheActivity::Deleting => None,
        }
    }

    /// Review 201 R1: whether `run` is the run indexing right now -
    /// `false` for every other run (already replaced) and for every
    /// other activity.
    pub(crate) fn is_current_indexing_run(&self, run: u64) -> bool {
        self.current_indexing_run() == Some(run)
    }

    /// Review 201 R3: which cause-key suffix names the activity
    /// currently blocking a refused delete/prune request - the whole
    /// sentence this picks out lives in i18n (e.g.
    /// `toast.cache_delete_refused.body.indexing`), never a fragment
    /// substituted into a template (R3's own fix: a fragment like
    /// `{activity}` cannot carry either language's grammar, and the
    /// `Idle` case used to exist only so the substitution could never
    /// panic - removed outright, since `Idle` never blocks anything).
    /// `None` for `Idle`, which is never the cause of a refusal.
    fn blocking_cause_key(&self) -> Option<&'static str> {
        match self {
            CacheActivity::Idle => None,
            CacheActivity::Indexing { .. } => Some("indexing"),
            CacheActivity::Pruning => Some("pruning"),
            CacheActivity::Deleting => Some("deleting"),
        }
    }

    /// `Idle` may start indexing; an `Indexing` run may be replaced by a
    /// new one for a different path (RFC 047's single-task rule - the
    /// one allowed same-state transition). `Pruning`/`Deleting` refuse -
    /// every other same-state transition is refused too (see the 16-pair
    /// table in `tests/cache_activity.rs`).
    ///
    /// `run` is the identity `App::begin_indexing` just assigned
    /// (review 201 R1) - stored as part of `Indexing` so a later
    /// completion can tell this run apart from whichever one replaces
    /// it.
    ///
    /// Returns `Result`, itself already `#[must_use]` in `std` - an
    /// explicit `#[must_use]` here would be clippy's own
    /// `double_must_use` (every call site ignoring this must still be
    /// a deliberate, explicit decision - review 201 R1: never a silent
    /// `let _ =`).
    pub(crate) fn begin_indexing(
        &mut self,
        path: PathBuf,
        run: u64,
    ) -> Result<(), ActivityRefused> {
        match self {
            CacheActivity::Idle | CacheActivity::Indexing { .. } => {
                *self = CacheActivity::Indexing { path, run };
                Ok(())
            }
            CacheActivity::Pruning | CacheActivity::Deleting => Err(ActivityRefused),
        }
    }

    /// Only `Idle` may start pruning.
    pub(crate) fn begin_pruning(&mut self) -> Result<(), ActivityRefused> {
        self.begin_from_idle(CacheActivity::Pruning)
    }

    /// Only `Idle` may start deleting.
    pub(crate) fn begin_deleting(&mut self) -> Result<(), ActivityRefused> {
        self.begin_from_idle(CacheActivity::Deleting)
    }

    fn begin_from_idle(&mut self, next: CacheActivity) -> Result<(), ActivityRefused> {
        if self.is_idle() {
            *self = next;
            Ok(())
        } else {
            Err(ActivityRefused)
        }
    }

    /// Review 201 R1: ends `Indexing`, but only the run that is still
    /// current - a completion for a run already replaced (the
    /// single-task rule let a newer one take over before this one's
    /// completion arrived) is refused, and changes nothing. This is
    /// what used to be `finish()`'s one-size-fits-all "any busy state
    /// -> Idle", which let a stale completion end whatever run
    /// happened to be current at the time, not the one it actually
    /// belonged to.
    pub(crate) fn finish_indexing(&mut self, run: u64) -> Result<(), ActivityRefused> {
        if self.is_current_indexing_run(run) {
            *self = CacheActivity::Idle;
            Ok(())
        } else {
            Err(ActivityRefused)
        }
    }

    /// Review 201 R1: ends `Pruning` - refused from anything else,
    /// including `Indexing`/`Deleting` (R1's "typed endings": each
    /// ending now succeeds only from its own matching state).
    pub(crate) fn finish_pruning(&mut self) -> Result<(), ActivityRefused> {
        if matches!(self, CacheActivity::Pruning) {
            *self = CacheActivity::Idle;
            Ok(())
        } else {
            Err(ActivityRefused)
        }
    }

    /// Review 201 R1: ends `Deleting` - refused from anything else.
    pub(crate) fn finish_deleting(&mut self) -> Result<(), ActivityRefused> {
        if matches!(self, CacheActivity::Deleting) {
            *self = CacheActivity::Idle;
            Ok(())
        } else {
            Err(ActivityRefused)
        }
    }
}

pub struct App {
    /// RFC 041, RFC 017 Fatal-startup tier: set when arama could not
    /// resolve or create even one of its three data locations (settings,
    /// data, cache) and therefore has nowhere to persist anything.
    /// `view()` renders only a blocking message when this is `Some` —
    /// every other field below still gets its ordinary (degraded)
    /// fallback value so construction never has to special-case around a
    /// half-built `App`, but none of it is shown.
    fatal_startup_error: Option<String>,
    /// `None` only alongside `fatal_startup_error: Some(_)` - there is
    /// nowhere to save to. `save_settings` no-ops in that case; `view()`
    /// never renders anything that could call it.
    settings_manager: Option<ConfigManager<Settings>>,
    setup: Setup,
    gallery: Gallery,
    header: Header,
    aside: Aside,
    footer: Footer,
    context_menu: ContextMenu,
    dialog: Option<Dialog>,
    toasts: Vec<Toast<Message>>,
    toast_id_counter: u64,
    settings: Settings,
    ffmpeg_runtime: FfmpegDiscoveryRuntime,
    ffmpeg_authority: update::ffmpeg::state::FfmpegAuthority<FfmpegToolchain>,
    dir_node: Option<DirNode>,
    image_cell_path: Option<PathBuf>,
    /// T100: the one cache-activity state - see `CacheActivity`'s own
    /// comment.
    cache_activity: CacheActivity,
    /// Review 201 R1: the run identity `begin_indexing` hands out next -
    /// monotonic, never reused, regardless of whether the attempt it
    /// backs actually succeeds. Lives outside `CacheActivity` itself
    /// (it survives across every return to `Idle`, which is the whole
    /// point - a value that reset with the state could repeat).
    next_cache_run: u64,
    /// T100 (handoff §6.3): at most one deferred indexing request - the
    /// latest folder choice or Settings change made while `Pruning` or
    /// `Deleting` is in progress. Starts automatically once
    /// `cache_activity` returns to `Idle` (success or failure); a later
    /// request simply replaces an earlier one, by construction (§10:
    /// never a queue of more than one).
    pending_indexing: Option<PendingIndexing>,
    /// Handle for the active thumbnail-cache or embedding task, used to
    /// abort it when the user switches to a different directory.
    task_handle: Option<iced::task::Handle>,
    /// RFC 047 S3.2: shared cooperative-cancellation signal for the
    /// currently in-flight indexing run (thumbnail phase, then embedding
    /// phase). Created fresh in `handle_cache_require`; Stop and a
    /// directory switch both set it, alongside aborting `task_handle`.
    /// `task_handle.abort()` alone stops the *next* unit of work the
    /// outer `Task` would start (it works by no longer polling the
    /// future); it does nothing about work already dispatched onto a
    /// `spawn_blocking` thread, which keeps running in the background
    /// regardless. This flag is checked *before* dispatching each new
    /// chunk, so it is the mechanism that actually stops new work from
    /// starting, independent of `Task` polling semantics - see
    /// `handle_cache_require`'s own comment for the full reasoning.
    cancel_flag: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// RFC 047 S3.4/S7.1: true only once the embedding phase for the
    /// currently loaded directory has *completed*, never merely started.
    /// Reset to `false` at the start of every new run and on Stop; set to
    /// `true` only in `handle_embedding_cache_finished`, which an
    /// aborted task's completion message never reaches (confirmed
    /// against `iced_runtime::task::Handle::abort`'s own
    /// `futures::stream::abortable`-based implementation). Read alongside
    /// `gallery.has_a_folder_with_two_files()` (file count; renamed T089)
    /// to gate the Similarity Pairs button: a partially-indexed directory
    /// must not present itself as fully indexed.
    embedding_completed: bool,
    /// Shared cancellation/progress state for the in-flight similar-pairs
    /// scan, `cancel()`-ed when its dialog closes. Review 161 #2:
    /// `Task::abortable()`'s `Handle` cannot do this job - aborting a
    /// `tokio::task::spawn_blocking` task has no effect on the blocking
    /// closure itself, confirmed against tokio's own source
    /// (`ScanControl`'s own doc comment, in
    /// `arama_ai::pipeline::score::similarity::scan_control`, has the
    /// citation). Also read by `subscription()` to poll progress while a
    /// scan is running.
    similar_pairs_scan:
        Option<std::sync::Arc<arama_ai::pipeline::score::similarity::scan_control::ScanControl>>,
    /// Review 162 (T061's second rework): incremented each time a pair
    /// scan starts, and handed to that scan's `default_task` so its
    /// eventual `EmbeddingsReady` carries the value it started with. A
    /// close-then-reopen cannot abort the old, unabortable scan (see
    /// `similar_pairs_scan`'s own comment); this is what lets
    /// `handle_similar_pairs_dialog_message` tell its late, partial
    /// result apart from the new scan's and drop it instead of accepting
    /// it as current.
    similar_pairs_scan_generation: u64,
    /// Currently displayed top-level page.
    nav_page: NavPage,
    /// Settings page widget — persistent so tab state is preserved across
    /// navigation.
    settings_page: dialog::settings_dialog::SettingsDialog,
    /// Cache control page (RFC 004) — persistent so rows and filter
    /// survive navigation.
    cache_page: CachePage,
    /// Whether the Explorer aside tree pane is currently open.
    /// Closed by default so the gallery has full width on startup.
    /// Session-only: not persisted across restarts.
    aside_open: bool,
    /// Review 209 (R6): the window's real scale factor - see
    /// `Message::WindowScaleFactorChanged`'s own doc comment for why
    /// this is tracked at all. Starts at `1.0` (the only sane default
    /// before the startup task's own first real reading lands, a few
    /// frames later at most) rather than `Option<f32>`/unknown: every
    /// caller that will eventually read this wants a number to compute
    /// `side_px` with immediately, not a third state to handle.
    window_scale_factor: f32,
}

#[derive(Clone, Debug)]
enum Dialog {
    MediaFocusDialog(dialog::media_focus_dialog::MediaFocusDialog),
    SimilarPairsDialog(dialog::similar_pairs_dialog::SimilarPairsDialog),
    /// Task 039: arama's first destructive-action confirmation surface.
    Confirm(dialog::confirm_dialog::ConfirmDialog),
}

fn setup_complete(finished: bool, ready: bool) -> bool {
    finished || ready
}

fn setup_became_complete(was_complete: bool, finished: bool, ready: bool) -> bool {
    !was_complete && setup_complete(finished, ready)
}

/// RFC 053 §2.2: half of a 1920 × 1080 screen at 125 % scaling (the
/// commonest laptop setting), minus a margin for the window frame - so
/// arama fits beside a file manager, each on half the screen. Below
/// this, the layout changes (T063); the minimum itself does not grow to
/// accommodate it.
const MIN_WINDOW_WIDTH: f32 = 760.0;
/// RFC 053 §2.2: the smallest common laptop screen, 1366 × 768 at 125 %
/// scaling, is 1093 × 614 logical px; a taskbar (≈ 48) and a title bar
/// (≈ 31) leave about 1093 × 535 of content on a maximised window. 520
/// sits below that with a margin, so the minimum itself is never larger
/// than the screen a user is trying to fit it on.
const MIN_WINDOW_HEIGHT: f32 = 520.0;
/// RFC 053 §2.2: the launch size must fit inside the same 1093 × 535
/// logical px the minimum is sized against - the handoff's own default,
/// kept as-is because Phase 0 (T074) investigated what the harness can
/// measure, not what launch width the layout itself prefers, so it
/// established no reason to deviate from it.
const LAUNCH_WINDOW_WIDTH: f32 = 1024.0;
const LAUNCH_WINDOW_HEIGHT: f32 = MIN_WINDOW_HEIGHT;

/// RFC 053 §6.2 (review 165, P1): the product name, exactly as
/// `packaging/linux/io.github.nabbisen.arama.desktop`'s `Name=` spells
/// it, in every locale - not the toolkit's own `"{title} - Iced"`
/// default (`iced_program` 0.14.0, `src/lib.rs:90`), which every
/// platform would otherwise show in the taskbar, window switcher and
/// title bar.
const WINDOW_TITLE: &str = "arama";
/// RFC 053 §6.2: `packaging/linux/io.github.nabbisen.arama.desktop`'s
/// own basename - the value iced's own documentation for
/// `platform_specific.application_id` (`iced_core` 0.14.0,
/// `window/settings/linux.rs`) advises matching, so a Linux desktop
/// environment can group this window with that launcher entry and show
/// its icon instead of a generic one. On X11, winit sets `WM_CLASS` from
/// the same value.
///
/// T091 (RFC 051 §5 step 2): renamed from `"arama"` to a reverse-DNS id
/// for Flathub, which requires `io.github.<owner>` with at least four
/// components. This is the *window's* id, matched to the desktop file's
/// basename below - it does not touch where arama stores data
/// (`ProjectDirs::from("", "", "arama")`, `env/src/dir.rs`), which keeps
/// using the plain `"arama"` string it always has, so no user's existing
/// settings or cache move.
#[cfg(target_os = "linux")]
const LINUX_APPLICATION_ID: &str = "io.github.nabbisen.arama";

/// RFC 053 §6.2/§7: `App::start`'s own window configuration, extracted
/// so a test can read it directly without launching a real window
/// (`iced::Result`'s `.run()` blocks on the platform event loop).
fn window_settings() -> iced::window::Settings {
    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
    let mut platform_specific = iced::window::settings::PlatformSpecific::default();
    #[cfg(target_os = "linux")]
    {
        platform_specific.application_id = LINUX_APPLICATION_ID.to_owned();
    }

    iced::window::Settings {
        size: iced::Size::new(LAUNCH_WINDOW_WIDTH, LAUNCH_WINDOW_HEIGHT),
        min_size: Some(iced::Size::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT)),
        platform_specific,
        ..iced::window::Settings::default()
    }
}

/// RFC 052 §2.2: `.settings(App::settings())` below is evaluated eagerly,
/// as `start()`'s own expression is built - entirely before `.run()`
/// starts the event loop and calls `App::new()` for the first time. By
/// then it is too late for `App::new()`'s own `arama_theme::set_theme`/
/// `set_text_scale` calls to affect `App::settings()`'s
/// `default_text_size`, which has already been computed from whatever
/// the globals held at their process-start defaults (`Light`,
/// `TextScale::Default`). Theme got away with this by coincidence: all
/// four built-in presets share one `Typography` (RFC 043 §3.1's own
/// comment already notes this), so a wrong preset here was never
/// observable. Text size does not share that coincidence - without this
/// preload, a persisted `Large`/`Larger` choice would never be visible
/// in `default_text_size`, even after a restart.
///
/// Loads the same way `App::new()` does and applies only the two
/// globals that `App::settings()` reads from; `App::new()` still reloads
/// and reapplies both afterward (redundant, not wrong - see its own
/// comment), so a failure here has no user-visible effect beyond the
/// one `App::new()` already reports through its normal startup-notice
/// path.
fn preload_theme_and_text_scale() {
    let Ok(locations) = data_locations::resolve_and_prepare_locations() else {
        return;
    };
    let Ok(settings) = locations.settings_manager.load_or_default() else {
        return;
    };
    arama_theme::set_theme(settings.theme);
    arama_theme::set_text_scale(settings.text_scale);
}

impl App {
    pub fn start() -> iced::Result {
        preload_theme_and_text_scale();
        iced::application(App::new, App::update, App::view)
            .subscription(App::subscription)
            .settings(App::settings())
            .window(window_settings())
            .title(WINDOW_TITLE)
            .theme(app_theme)
            .run()
    }

    fn new() -> (Self, Task<Message>) {
        let mut startup_toasts: Vec<Toast<Message>> = vec![];
        let mut toast_id_counter: u64 = 0;
        let mut startup_notices: Vec<StartupNotice> = vec![];

        // RFC 041, RFC 017 Fatal-startup tier: resolving and creating the
        // three data locations is a startup precondition, checked before
        // anything else runs. A failure here is fatal, not a toast the
        // user might miss - arama has nowhere to persist anything. The
        // rest of this function still runs on its existing degraded
        // fallbacks (Settings::default(), Setup::fallback(), ...) so
        // construction never has to special-case a half-built App; view()
        // is what actually hides all of it behind the blocking message.
        let (locations, fatal_startup_error) = match data_locations::resolve_and_prepare_locations()
        {
            Ok(locations) => (Some(locations), None),
            Err(message) => (None, Some(message)),
        };

        // RFC 041 §7: resolved locations must be discoverable without a
        // debugger - this is the only output a headless/CI run produces,
        // so a failing migration or startup can still be diagnosed from
        // captured stderr alone.
        match &locations {
            Some(locations) => diagnostic(&data_locations::describe_locations(locations)),
            None => diagnostic(&data_locations::describe_unresolved(
                fatal_startup_error.as_deref().unwrap_or("unknown error"),
            )),
        }

        if let Some(locations) = &locations {
            startup_notices.extend(data_locations::migrate_application_data(locations));
        }

        let settings = match &locations {
            Some(locations) => match locations.settings_manager.load_or_default() {
                Ok(settings) => settings,
                Err(err) => {
                    startup_notices.push(StartupNotice::warning(
                        t("settings.load_error.title"),
                        format!(
                            "{}: {}",
                            t("settings.load_error.body"),
                            settings_error_message(&err)
                        ),
                    ));
                    Settings::default()
                }
            },
            None => Settings::default(),
        };
        let ffmpeg_runtime = FfmpegDiscoveryRuntime::default();
        let setup = match Setup::default() {
            Ok(s) => s,
            Err(err) => {
                startup_notices.push(StartupNotice::error(
                    t("notice.setup_init_failed.title"),
                    format!("{}: {err}", t("notice.setup_init_failed.body")),
                ));
                Setup::fallback()
            }
        };

        let root_dir_path = if settings.root_dir_path.is_empty() {
            "."
        } else {
            settings.root_dir_path.as_str()
        }
        .to_owned();
        let target_media_type = settings.target_media_type;
        let sub_dir_depth_limit = settings.sub_dir_depth_limit;
        let thumbnail_size = settings.thumbnail_size;
        let cache_lookup_strategy = settings.cache_lookup_strategy;
        let similarity_threshold = settings.similarity_threshold;
        let locale = settings.locale;
        set_locale(locale);
        let theme = settings.theme;
        let text_scale = settings.text_scale;
        let ffmpeg_location = settings.ffmpeg_location;
        arama_theme::set_theme(theme);
        // RFC 052 §2.2: redundant with `start()`'s own preload below
        // (which runs first and is what `App::settings()` actually
        // observes) - kept here too, same as `set_theme` just above,
        // so `arama_theme::tokens()` is correct for every `view()` call
        // even if the preload step is ever refactored away. Safe to
        // call again: nothing has rendered yet, so this cannot produce
        // the half-scaled interface the settings-change handler must
        // avoid (RFC 052 §1) - that risk is specific to calling it
        // *after* a render has already happened with the old scale.
        arama_theme::set_text_scale(text_scale);

        let startup_root =
            startup_dir_node(&root_dir_path, &target_media_type, sub_dir_depth_limit);
        startup_notices.extend(startup_root.notices);
        let start_cache_on_startup =
            setup_complete(setup.finished, setup.ready()) && startup_root.dir_node.is_some();
        // T100 / review 201 R1: `Idle -> Indexing` always succeeds -
        // nothing else can be running this early in startup, so there
        // is nothing to defer and nothing a refusal could mean here.
        // Constructed directly rather than through `begin_indexing`'s
        // `Result` (R1: no `let _ =` on a transition, not even a
        // guaranteed one) - run 0 is the first run this process will
        // ever hand out, and `next_cache_run` starts at 1 to match.
        let mut cache_activity = CacheActivity::Idle;
        let mut next_cache_run: u64 = 0;
        if start_cache_on_startup {
            cache_activity = CacheActivity::Indexing {
                path: PathBuf::from(&root_dir_path),
                run: next_cache_run,
            };
            next_cache_run += 1;
        }

        let settings = Settings {
            root_dir_path,
            target_media_type,
            sub_dir_depth_limit,
            thumbnail_size,
            cache_lookup_strategy,
            similarity_threshold,
            locale,
            theme,
            text_scale,
            ffmpeg_location,
        };

        let header = Header::new(&settings.root_dir_path);
        let aside = Aside::new(matches!(cache_activity, CacheActivity::Indexing { .. }));
        let dir_node_count = startup_root
            .dir_node
            .as_ref()
            .map(DirNode::count)
            .unwrap_or_default();
        let footer = Footer::new(thumbnail_size, dir_node_count.files, dir_node_count.dirs);
        let dialog = None;
        let settings_page = dialog::settings_dialog::SettingsDialog::new(
            &settings.target_media_type,
            settings.sub_dir_depth_limit,
            settings.similarity_threshold,
            settings.locale,
            settings.theme,
            settings.text_scale,
            settings.ffmpeg_location.clone(),
        );

        let gallery = Gallery::new();

        let context_menu_point = Point::default();
        let context_menu = ContextMenu::new(context_menu_point, thumbnail_size);

        push_startup_notices(&mut startup_toasts, &mut toast_id_counter, startup_notices);

        let setup_task = setup.initial_task().map(Message::SetupMessage);
        let mut ffmpeg_authority =
            update::ffmpeg::state::FfmpegAuthority::new(settings.ffmpeg_location.clone());
        let ffmpeg_epoch = ffmpeg_authority.begin(
            message::FfmpegRequestIntent::Startup,
            settings.ffmpeg_location.clone(),
        );
        let ffmpeg_task = update::ffmpeg::request_task(
            &ffmpeg_runtime,
            settings.ffmpeg_location.clone(),
            ffmpeg_epoch,
        );
        let cache_task = if start_cache_on_startup {
            // Review 201 R5: run 0 - the first run this process will
            // ever hand out, matching `next_cache_run`'s own starting
            // value just above; nothing else can be running this
            // early in startup for this run to need telling apart
            // from.
            Task::done(Message::CacheRequire {
                target: None,
                run: 0,
            })
        } else {
            Task::none()
        };
        // Review 209 (R6): the window's own real scale factor, read
        // once the window actually exists - `iced::window::latest()`
        // (`Task<Option<window::Id>>`) first, then `iced::window::
        // scale_factor(id)` (`Task<f32>`) for that window; `None` (no
        // window yet, which should not happen for a normal launch)
        // keeps the `1.0` default above rather than guessing.
        let window_scale_factor_task = iced::window::latest()
            .then(|window_id| match window_id {
                Some(id) => iced::window::scale_factor(id),
                None => Task::done(1.0),
            })
            .map(Message::WindowScaleFactorChanged);
        let task = Task::batch([setup_task, ffmpeg_task, cache_task, window_scale_factor_task]);

        (
            Self {
                fatal_startup_error,
                settings_manager: locations.map(|locations| locations.settings_manager),
                setup,
                gallery,
                header,
                aside,
                footer,
                context_menu,
                dialog,
                toasts: startup_toasts,
                toast_id_counter,
                settings,
                ffmpeg_runtime,
                ffmpeg_authority,
                dir_node: startup_root.dir_node,
                image_cell_path: None,
                cache_activity,
                next_cache_run,
                pending_indexing: None,
                task_handle: None,
                cancel_flag: None,
                embedding_completed: false,
                similar_pairs_scan: None,
                similar_pairs_scan_generation: 0,
                nav_page: NavPage::Explorer,
                settings_page,
                cache_page: CachePage::default(),
                aside_open: false,
                window_scale_factor: 1.0,
            },
            task,
        )
    }

    fn save_settings(&mut self) -> bool {
        // `None` only when startup hit the Fatal-startup path (RFC 041) -
        // nothing in that state is ever shown to the user, so a silent
        // no-op here is correct, not a swallowed error.
        let Some(manager) = &self.settings_manager else {
            return false;
        };
        match manager.save(&Settings {
            root_dir_path: self.settings.root_dir_path.to_owned(),
            target_media_type: self.settings.target_media_type.to_owned(),
            sub_dir_depth_limit: self.settings.sub_dir_depth_limit,
            thumbnail_size: self.settings.thumbnail_size,
            cache_lookup_strategy: self.settings.cache_lookup_strategy,
            similarity_threshold: self.settings.similarity_threshold,
            locale: self.settings.locale,
            theme: self.settings.theme,
            text_scale: self.settings.text_scale,
            ffmpeg_location: self.settings.ffmpeg_location.clone(),
        }) {
            Ok(()) => true,
            Err(err) => {
                self.push_error_toast(t("settings.save_error.title"), settings_error_message(&err));
                false
            }
        }
    }

    /// Sync the aside's own processing flag (RFC 047's single-task rule;
    /// the tree blocks user navigation while actively indexing) from the
    /// one state. Call after every `cache_activity` mutation that could
    /// change whether indexing is what's running.
    fn sync_aside_processing(&mut self) {
        self.aside.set_processing(matches!(
            self.cache_activity,
            CacheActivity::Indexing { .. }
        ));
    }

    /// Review 201 R5: starts indexing `path`, assigning it a fresh run
    /// identity first - monotonic, never reused, regardless of whether
    /// this attempt succeeds. The returned id must be threaded through
    /// `Message::CacheRequire`'s own `run` field by the caller (every
    /// start path does this - `begin_or_defer_indexing_reuse`/
    /// `begin_or_defer_indexing_explicit` in
    /// `app/src/core/update/cache.rs`), rather than read back off
    /// `self.cache_activity` once `handle_cache_require` runs. An
    /// earlier version did the latter, under the false assumption that
    /// `handle_cache_require` is always reached "synchronously, right
    /// after this call" - false, because every start path returns
    /// `Task::done(Message::CacheRequire { .. })`, a separate message
    /// the runtime can reorder against other messages (two quick
    /// folder selections can each queue one before either is handled).
    /// Threading the run through the message itself is what lets
    /// `handle_cache_require` tell its own message apart from one
    /// belonging to a run already replaced by the time it is handled -
    /// the same guarantee `ThumbnailCacheFinished`/
    /// `EmbeddingCacheFinished` already have (R1).
    pub(super) fn begin_indexing(&mut self, path: PathBuf) -> Result<u64, ActivityRefused> {
        let run = self.next_cache_run;
        self.next_cache_run += 1;
        self.cache_activity.begin_indexing(path, run)?;
        Ok(run)
    }

    fn thumbnail_size_update(&mut self, thumbnail_size: u16) {
        self.settings.thumbnail_size = thumbnail_size;
        self.save_settings();
    }

    fn image_cell_path_update(&mut self, path: Option<PathBuf>) {
        self.image_cell_path = path;
        self.footer
            .update_image_cell_path(self.image_cell_path.to_owned());
    }

    /// Push a transient error toast to the notification queue.
    fn push_error_toast(&mut self, title: impl Into<String>, body: impl Into<String>) {
        self.push_toast(ToastIntent::Error, title, body);
    }

    fn push_success_toast(&mut self, title: impl Into<String>, body: impl Into<String>) {
        self.push_toast(ToastIntent::Success, title, body);
    }

    fn push_warning_toast(&mut self, title: impl Into<String>, body: impl Into<String>) {
        self.push_toast(ToastIntent::Warning, title, body);
    }

    /// T100 (handoff §6.4/§6.5) / review 201 R3: the state refused a
    /// delete/prune request that arrived while it was not `Idle`.
    /// `body_key_prefix` names the action ("toast.cache_delete_refused"
    /// or "toast.cache_prune_refused"); the cause actually blocking it
    /// (`Indexing`/`Pruning`/`Deleting`) picks which of that action's
    /// own complete, dedicated sentences to use -
    /// `toast.cache_delete_refused.body.indexing`,
    /// `...body.pruning`, `...body.deleting` and their prune
    /// counterparts. R3's own fix: never a sentence with a lowercase
    /// fragment (`{activity}`) substituted in, which could not carry
    /// either language's grammar, and never a case (`activity.idle`)
    /// that exists only so a substitution could not panic - `Idle`
    /// cannot reach here at all (asserted below), since a refusal
    /// leaves `cache_activity` exactly as it was, and only a non-`Idle`
    /// state ever refuses one of these requests.
    pub(crate) fn push_cache_activity_refused_toast(
        &mut self,
        title_key: &str,
        body_key_prefix: &str,
    ) {
        let Some(cause) = self.cache_activity.blocking_cause_key() else {
            // Not reachable from a real refusal (`begin_deleting`/
            // `begin_pruning` only ever refuse from a non-`Idle`
            // state, and a refusal changes nothing) - defensive, not a
            // silent `let _ =` (review 201 R1's own rule extends to
            // this refusal path too): logged, and nothing user-facing
            // is shown for a cause that does not exist.
            diagnostic(
                "push_cache_activity_refused_toast called while cache_activity is Idle - no \
                 real blocker to name",
            );
            return;
        };
        let title = t(title_key);
        let body = t(&format!("{body_key_prefix}.{cause}"));
        self.push_error_toast(title, body);
    }

    fn push_toast(
        &mut self,
        intent: ToastIntent,
        title: impl Into<String>,
        body: impl Into<String>,
    ) {
        let id = self.toast_id_counter;
        self.toast_id_counter += 1;
        self.toasts.push(Toast::new(
            id,
            intent,
            title,
            body,
            Message::ToastDismiss(id),
        ));
    }
}

/// The iced base theme for the active preset (RFC 011, layer C).
///
/// A free function (rather than a closure) so the `Fn(&State) -> Theme`
/// bound resolves with a fully general state lifetime for iced's `ThemeFn`.
fn app_theme(_state: &App) -> iced::Theme {
    arama_theme::iced_theme()
}

pub(crate) struct StartupNotice {
    intent: ToastIntent,
    title: String,
    body: String,
}

impl StartupNotice {
    fn error(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            intent: ToastIntent::Error,
            title: title.into(),
            body: body.into(),
        }
    }

    pub(crate) fn warning(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            intent: ToastIntent::Warning,
            title: title.into(),
            body: body.into(),
        }
    }
}

struct StartupRoot {
    dir_node: Option<DirNode>,
    notices: Vec<StartupNotice>,
}

fn push_startup_notices(
    startup_toasts: &mut Vec<Toast<Message>>,
    toast_id_counter: &mut u64,
    notices: Vec<StartupNotice>,
) {
    for notice in notices {
        let id = *toast_id_counter;
        *toast_id_counter += 1;
        startup_toasts.push(Toast::new(
            id,
            notice.intent,
            notice.title,
            notice.body,
            Message::ToastDismiss(id),
        ));
    }
}

fn settings_error_message(err: &ConfigError) -> String {
    match err {
        ConfigError::Io(err) => format!("{}: {err}", t("settings.error.io")),
        ConfigError::Serialize(err) => format!("{}: {err}", t("settings.error.serialize")),
        ConfigError::Deserialize(err) => format!("{}: {err}", t("settings.error.deserialize")),
        ConfigError::InvalidPathComponent(component) => {
            format!(
                "{}: {component}",
                t("settings.error.invalid_path_component")
            )
        }
        ConfigError::Platform(error) => format!("{}: {error}", t("settings.error.platform")),
        // ConfigError is not #[non_exhaustive]; upstream has already added a
        // variant in each of two prior minor releases without one. Keep the
        // specific arms above for better messages, but this arm is what
        // stops the next such minor from breaking this build. Unreachable
        // today, by construction — that's the insurance, not a mistake.
        #[allow(unreachable_patterns)]
        _ => format!("{}: {err}", t("settings.error.generic")),
    }
}

fn startup_dir_node(
    root_dir_path: &str,
    target_media_type: &TargetMediaType,
    sub_dir_depth_limit: u8,
) -> StartupRoot {
    let root = Path::new(root_dir_path);
    if !root.is_dir() {
        return StartupRoot {
            dir_node: None,
            notices: vec![StartupNotice::warning(
                t("startup.root_dir_unavailable.title"),
                format!(
                    "{}: {}",
                    t("startup.root_dir_unavailable.body"),
                    root.display()
                ),
            )],
        };
    }

    let report = dir_node(root, target_media_type, sub_dir_depth_limit);
    let notices = if report.errors.is_empty() {
        vec![]
    } else {
        vec![StartupNotice::warning(
            t("startup.root_scan_warning.title"),
            format!(
                "{}: {}",
                t("startup.root_scan_warning.body"),
                walk_errors_summary(&report.errors)
            ),
        )]
    };

    StartupRoot {
        dir_node: Some(report.tree),
        notices,
    }
}

fn dir_node(
    root_dir_path: &Path,
    target_media_type: &TargetMediaType,
    sub_dir_depth_limit: u8,
) -> swdir::WalkReport {
    let mut extension_allowlist: Vec<&str> = vec![];
    if target_media_type.include_image {
        extension_allowlist.extend(IMAGE_EXTENSION_ALLOWLIST);
    }
    if target_media_type.include_video {
        extension_allowlist.extend(VIDEO_EXTENSION_ALLOWLIST);
    }

    // If the allowlist fails (e.g. an extension string is malformed), walk
    // without filtering rather than panicking.
    let recurse = if 0 < sub_dir_depth_limit {
        Recurse::Depth(sub_dir_depth_limit as usize)
    } else {
        Recurse::None
    };

    let scanner = Swdir::new().root_path(root_dir_path).recurse(recurse);
    let scanner = match FilterRule::extension_allowlist(extension_allowlist.iter().copied()) {
        Ok(filter) => scanner.filter(filter),
        Err(err) => {
            diagnostic(&format!(
                "extension allowlist error (walking without filter): {err}"
            ));
            scanner
        }
    };

    scanner.walk()
}

fn walk_errors_summary(errors: &[WalkError]) -> String {
    let first = errors.first().map(ToString::to_string).unwrap_or_default();
    if errors.len() == 1 {
        first
    } else {
        format!(
            "{first}; {}",
            t_with(
                "startup.scan_errors_total",
                &[("{count}", &errors.len().to_string())]
            )
        )
    }
}

/// Task 023: `ARAMA_DATA_HOME` and the process's current directory are
/// both process-global state. Every test in this crate that mutates either
/// one (here in `core::tests` and in `core::view::tests`) holds this lock
/// for the full mutation window, so no two such tests can interleave
/// regardless of how the suite is invoked - not just under native-smoke's
/// one-`--exact`-test-per-process convention, but also a local
/// `cargo test -- --ignored` bulk run. The same defect class as Task 023's
/// Defect 1 (`env/src/dir.rs`'s `ARAMA_DATA_HOME` race); the pure-seam fix
/// used there doesn't apply cleanly to these tests because their entire
/// point is exercising the real, env-reading `App::new()` startup path
/// end-to-end, not a unit in front of it - so this is the task's own
/// second-preference route (serialise), used deliberately, not as a
/// smaller effort than the first.
#[cfg(test)]
pub(crate) static ARAMA_DATA_HOME_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub(crate) mod test_support;

#[cfg(test)]
mod tests;
