//! T108 rework (review 208 round 4, R3): "nothing is focused" (the
//! widget-crate probe, `crates/ui/widgets/src/dialog/settings_dialog/
//! tab/ai_settings/focus_after_pressing_a_vanishing_control.rs`) is
//! half the answer. What matters to a keyboard user is where the *next*
//! Tab lands - the control after the one that vanished, in the same
//! place (what snora promises for a *disabled* control), or the first
//! control of the window (starting over). Tab is answered by snora's
//! own `render()` since 0.77 (RFC-161, see `update/keyboard.rs`'s own
//! doc comment on `KeyRoute`) - a widget-crate test cannot see that, so
//! this goes through the real `App::view()`, like `tab_stop_inventory.rs`.
//!
//! **Six sites, not five** (the review's own correction): CLIP *Load*,
//! ffmpeg *Recheck* (`Missing` and the catch-all failure branch),
//! wav2vec2 *Get*/*Retry*, and the downloader's own third *Recheck*
//! site (`crates/ui/main/src/core/components/setup/downloader/
//! view.rs:85`, a different dialog - the first-run Setup wizard, not
//! the Settings dialog). **CLIP Load is excluded here**: round 4
//! already accepted that its own button does not vanish on a
//! synchronous press (`ready()` only flips on a real completed
//! download, reasoned, not measured) - there is no "next Tab after it
//! vanished" question for a control that never vanishes in this
//! harness.
//!
//! **Simulating "send its message":** four of the five remaining sites
//! (everything but the downloader's) route through `ai_settings::
//! message::Message`, which has no public path from this crate (`app`):
//! `settings_dialog.rs` only re-exports the `AiSettings` type itself,
//! never its message module, and `mod tab;` is private. Two small
//! `pub(crate)`/`pub` setters were added for this (`AiSettings::
//! set_wav2vec2_downloading`, `AiSettings::set_wav2vec2_errored`,
//! re-exported on `SettingsDialog`), mirroring the existing
//! `set_ffmpeg_checking`/`set_ffmpeg_outcome` re-exports: each applies
//! the same synchronous state change the real message handler applies,
//! the same way `focus_after_setup_tab.rs` calls `Setup::
//! set_ffmpeg_ready(true)` directly rather than driving a real async
//! `Task`. The downloader's own `RecheckFfmpeg(usize)` *is* fully
//! public (`arama_ui_main::components::setup::downloader::message::
//! Message`), so that one site sends the real message.

use super::*;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Event, Font, Size, window};
use iced_test::runtime::{UserInterface, user_interface};

type Renderer = iced_test::renderer::Renderer;

/// Mirrors `control_width_matrix.rs`'s own `build` - duplicated, not
/// imported, matching this directory's own convention.
fn new_renderer() -> Renderer {
    let settings = App::settings();
    let default_font = match settings.default_font {
        Font::DEFAULT => Font::with_name("Fira Sans"),
        other => other,
    };
    for font in settings.fonts {
        iced_test::renderer::graphics::text::font_system()
            .write()
            .expect("write to font system")
            .load_font(font);
    }
    iced_test::futures::futures::executor::block_on(Renderer::new(
        default_font,
        settings.default_text_size,
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create new headless renderer")
}

fn build<'a>(
    element: impl Into<iced::Element<'a, Message, iced::Theme, Renderer>>,
    size: Size,
    cache: user_interface::Cache,
    renderer: &mut Renderer,
) -> UserInterface<'a, Message, iced::Theme, Renderer> {
    UserInterface::build(element, size, cache, renderer)
}

fn redraw(renderer: &mut Renderer, raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>) {
    let _ = raw.update(
        &[Event::Window(window::Event::RedrawRequested(
            iced_test::core::time::Instant::now(),
        ))],
        iced_test::core::mouse::Cursor::Unavailable,
        renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );
}

/// Every focusable's own traversal index, paired with whichever `text`
/// node comes right after it (the same pairing `WidthProbe`/`TextWidth`
/// use elsewhere in this codebase) - read both ways: by label (to find
/// a control with no `.id`) and by index (to name whatever sits right
/// after it, or is focused after a Tab).
#[derive(Default)]
struct LabelProbe {
    current_index: usize,
    last_focusable_index: Option<usize>,
    by_index: Vec<(usize, String)>,
}

impl LabelProbe {
    fn index_of(&self, label: &str) -> Option<usize> {
        self.by_index
            .iter()
            .find(|(_, text)| text == label)
            .map(|(index, _)| *index)
    }

    fn label_of(&self, index: usize) -> Option<&str> {
        self.by_index
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, text)| text.as_str())
    }
}

impl Operation<()> for LabelProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, _state: &mut dyn Focusable) {
        self.last_focusable_index = Some(self.current_index);
        self.current_index += 1;
    }

    fn text(&mut self, _id: Option<&Id>, _bounds: Rectangle, text: &str) {
        if let Some(index) = self.last_focusable_index
            && !self.by_index.iter().any(|(i, _)| *i == index)
        {
            self.by_index.push((index, text.to_string()));
        }
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

/// Focuses exactly the focusable at `target`, unfocusing every other
/// one - mirrors `crates/ui/widgets/.../focus_after_pressing_a_
/// vanishing_control.rs`'s own `FocusAt` (duplicated, different crate).
struct FocusAt {
    target: usize,
    current: usize,
}

impl Operation<()> for FocusAt {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if self.current == self.target {
            state.focus();
        } else {
            state.unfocus();
        }
        self.current += 1;
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

struct FocusProbe {
    index: usize,
    found: Option<(usize, Option<Id>)>,
}

impl Operation<()> for FocusProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.found = Some((self.index, id.cloned()));
        }
        self.index += 1;
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn current_focus(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Option<(usize, Option<Id>)> {
    let mut probe = FocusProbe {
        index: 0,
        found: None,
    };
    raw.operate(renderer, &mut probe);
    probe.found
}

fn labels(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> LabelProbe {
    let mut probe = LabelProbe::default();
    raw.operate(renderer, &mut probe);
    probe
}

const WINDOW: Size = Size::new(1280.0, 720.0);

/// What happened at one site: the label focus was confirmed on before
/// the press, what the pre-press tree says should logically be next
/// (the control right after the target, in the same traversal order),
/// what is focused right after the press (expected `None`, per round
/// 4's own result - re-confirmed here rather than assumed, since this
/// is a different harness), and what a real Tab keypress afterward
/// actually focuses.
#[derive(Debug)]
struct SiteResult {
    after_press: Option<(usize, Option<Id>)>,
    expected_successor_label: Option<String>,
    first_label_in_window: Option<String>,
    after_tab: Option<(usize, Option<Id>)>,
    after_tab_label: Option<String>,
    produced_messages_on_tab: usize,
}

/// One real frame cycle, the same sequence a real frame uses
/// (`UserInterface::build` -> `operate`/`update` -> `into_cache` ->
/// `build` again with the new `view()` and the carried `Cache`), plus a
/// second cycle's worth of `operate` for the Tab press itself (Tab does
/// not change `app`'s own state - `render()` answers it inside the
/// widget tree - so no third `build` is needed).
fn press_then_tab(mut app: App, target_label: &str, press: impl FnOnce(&mut App)) -> SiteResult {
    let mut renderer = new_renderer();

    let mut raw = build(
        app.view(),
        WINDOW,
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    let before_labels = labels(&renderer, &mut raw);
    let target_index = before_labels.index_of(target_label).unwrap_or_else(|| {
        panic!("label {target_label:?} not found in the built view - fixture is wrong")
    });
    let expected_successor_label = before_labels.label_of(target_index + 1).map(str::to_string);

    let mut focus_at = FocusAt {
        target: target_index,
        current: 0,
    };
    raw.operate(&renderer, &mut focus_at);
    let before = current_focus(&renderer, &mut raw);
    assert_eq!(
        before.map(|(index, _)| index),
        Some(target_index),
        "setup failed: {target_label:?} (index {target_index}) is not reported as focused \
         before the press"
    );

    // `raw` borrows `app` for its whole lifetime (`view`'s return type
    // ties the `Element` to `&self`) - `into_cache` must end that
    // borrow before `press` can mutate `app` below.
    let cache = raw.into_cache();
    press(&mut app);
    let mut raw = build(app.view(), WINDOW, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let after_press = current_focus(&renderer, &mut raw);

    let events: Vec<Event> = iced_test::simulator::tap_key(Key::Named(Named::Tab), None).collect();
    let mut produced = Vec::new();
    let _ = raw.update(
        &events,
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut produced,
    );

    let after_tab = current_focus(&renderer, &mut raw);
    let after_labels = labels(&renderer, &mut raw);
    let first_label_in_window = after_labels.label_of(0).map(str::to_string);
    let after_tab_label = after_tab
        .as_ref()
        .and_then(|(index, _)| after_labels.label_of(*index))
        .map(str::to_string);

    SiteResult {
        after_press,
        expected_successor_label,
        first_label_in_window,
        after_tab,
        after_tab_label,
        produced_messages_on_tab: produced.len(),
    }
}

fn report(site: &str, result: &SiteResult) {
    eprintln!(
        "=== {site}: after press -> {:?}; after Tab -> {:?} ({:?}), Tab produced {} \
         message(s); first stop in the window = {:?}; expected successor (same place) = \
         {:?} ===",
        result.after_press,
        result.after_tab,
        result.after_tab_label,
        result.produced_messages_on_tab,
        result.first_label_in_window,
        result.expected_successor_label,
    );
}

/// Mirrors `control_width_matrix.rs`'s own `with_scratch` - every test
/// here constructs a real `App`, which must never touch the real home
/// directory (standing rule: every arama run sets `ARAMA_DATA_HOME`
/// into `.git-exclude/tmp/`).
fn with_scratch<R>(name: &str, f: impl FnOnce() -> R) -> R {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home(name);
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }
    let result = f();
    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

fn open_settings_ai_tab(app: &mut App) {
    app.setup.finished = true;
    app.nav_page = NavPage::Settings;
    let _ = app.update(Message::SettingsDialogMessage(
        arama_ui_widgets::dialog::settings_dialog::message::Message::TabSelect(
            arama_ui_widgets::dialog::settings_dialog::Tab::Ai,
        ),
    ));
}

/// Site 49: ffmpeg *Recheck*, `FfmpegState::Missing` branch.
#[test]
fn ffmpeg_recheck_missing_next_tab() {
    use arama_env::ffmpeg_location::FfmpegLocationPreference;
    use arama_sidecar::media::video::video_engine::discovery::FfmpegDiscoveryOutcome;

    let result = with_scratch("ffmpeg-recheck-missing-next-tab", || {
        let mut app = App::new().0;
        open_settings_ai_tab(&mut app);
        app.settings_page.set_ffmpeg_outcome(
            FfmpegLocationPreference::Auto,
            &FfmpegDiscoveryOutcome::Missing,
        );

        press_then_tab(app, &arama_i18n::t("settings.ai.ffmpeg_recheck"), |app| {
            app.settings_page
                .set_ffmpeg_checking(FfmpegLocationPreference::Auto);
        })
    });
    report("ffmpeg_recheck/Missing (site 49)", &result);
    assert_eq!(
        result.after_press, None,
        "must vanish on press (re-confirmed)"
    );
}

/// Site 65: ffmpeg *Recheck*, catch-all failure branch (`InvalidPair`).
#[test]
fn ffmpeg_recheck_other_failure_next_tab() {
    use arama_env::ffmpeg_location::FfmpegLocationPreference;
    use arama_sidecar::media::video::video_engine::discovery::{FfmpegDiscoveryOutcome, PairIssue};

    let result = with_scratch("ffmpeg-recheck-other-failure-next-tab", || {
        let mut app = App::new().0;
        open_settings_ai_tab(&mut app);
        app.settings_page.set_ffmpeg_outcome(
            FfmpegLocationPreference::Auto,
            &FfmpegDiscoveryOutcome::InvalidPair(PairIssue::MissingMember),
        );

        press_then_tab(app, &arama_i18n::t("settings.ai.ffmpeg_recheck"), |app| {
            app.settings_page
                .set_ffmpeg_checking(FfmpegLocationPreference::Auto);
        })
    });
    report("ffmpeg_recheck/other-failure (site 65)", &result);
    assert_eq!(
        result.after_press, None,
        "must vanish on press (re-confirmed)"
    );
}

/// Site 133: wav2vec2 *Get*, `Missing` branch - the real default in a
/// fresh scratch `ARAMA_DATA_HOME`, needs no extra setup.
#[test]
fn wav2vec2_get_next_tab() {
    let result = with_scratch("wav2vec2-get-next-tab", || {
        let mut app = App::new().0;
        open_settings_ai_tab(&mut app);

        press_then_tab(app, &arama_i18n::t("settings.ai.wav2vec2_get"), |app| {
            app.settings_page.set_wav2vec2_downloading();
        })
    });
    report("wav2vec2_get (site 133)", &result);
    assert_eq!(
        result.after_press, None,
        "must vanish on press (re-confirmed)"
    );
}

/// Site 147: wav2vec2 *Retry*, `Errored` branch.
#[test]
fn wav2vec2_retry_next_tab() {
    let result = with_scratch("wav2vec2-retry-next-tab", || {
        let mut app = App::new().0;
        open_settings_ai_tab(&mut app);
        app.settings_page
            .set_wav2vec2_errored("disk full".to_string());

        press_then_tab(app, &arama_i18n::t("settings.ai.wav2vec2_retry"), |app| {
            app.settings_page.set_wav2vec2_downloading();
        })
    });
    report("wav2vec2_retry (site 147)", &result);
    assert_eq!(
        result.after_press, None,
        "must vanish on press (re-confirmed)"
    );
}

/// The sixth site: the downloader's own third *Recheck*
/// (`crates/ui/main/src/core/components/setup/downloader/view.rs:85`,
/// the `ExternalRequired` branch) - a different dialog, the first-run
/// Setup wizard. `Downloader::new`'s construction-time placeholder
/// (`DownloaderConfig::Ffmepg => DownloadState::ExternalRequired`) is
/// already the real default on a fresh `App::new()`, needing no extra
/// setup - and unlike the four `AiSettings` sites, `RecheckFfmpeg(id)`
/// has a fully public path, so the real message is sent, not a setter.
#[test]
fn downloader_recheck_next_tab() {
    use arama_ui_main::components::setup::downloader;
    use arama_ui_main::views::setup;

    // `setup_configs()` (`crates/ui/main/src/core/views/setup.rs`)
    // orders `[clip, wav2vec2, ffmpeg]` - index 2 is the ffmpeg
    // candidate, the only one `ExternalRequired` by construction.
    const FFMPEG_CANDIDATE_ID: usize = 2;

    let result = with_scratch("downloader-recheck-next-tab", || {
        let app = App::new().0;

        press_then_tab(app, &arama_i18n::t("setup.ffmpeg.recheck"), |app| {
            let _ = app.update(Message::SetupMessage(
                setup::message::Message::DownloaderMessage(
                    downloader::message::Message::RecheckFfmpeg(FFMPEG_CANDIDATE_ID),
                ),
            ));
        })
    });
    report("downloader_recheck (sixth site)", &result);
    assert_eq!(
        result.after_press, None,
        "must vanish on press (re-confirmed)"
    );
}
