//! Review 198 (T093 rework, H1), part 3: the real-window walk claimed
//! one Left arrow on the focused similarity slider moves it from 0.86
//! to 0.85, but could not confirm the number independently - the live
//! label was clipped to "0.8". This answers it headlessly, against the
//! *published* value (`Message::SimilarityThresholdChanged`'s own
//! carried `f32`), never the rendered label.
//!
//! The slider has no stable `Id` of its own
//! (`crates/ui/widgets/src/dialog/settings_dialog/tab/general_settings/
//! view.rs:96-110` never calls `.id(...)` on it), unlike Cache delete in
//! `enter_key_activation.rs` - so it cannot be focused by id the same
//! way. It is instead focused directly by its position in Tab order.
//!
//! **A hand count from source was wrong, and a real run caught it**:
//! side rail (3), plus the Settings dialog's four tab-selector buttons
//! (4), plus two checkboxes (`target_media_types`, 2), plus two arrow controls
//! (`sub_dir_depth_limit`), counts to index 11 for the slider - but a
//! first run landed index 11 on the *Locale* radio group instead
//! (`ArrowLeft` published `LocaleChanged(Ja)`, not
//! `SimilarityThresholdChanged`). Scanning every one of the General
//! tab's 15 stops for the one that actually responds with
//! `SimilarityThresholdChanged` (the scan itself is not kept here -
//! only its one-time result is: this constant, and this comment)
//! found it one earlier, at **index 10**: `Settings::default()`'s
//! `sub_dir_depth_limit` is `0`
//! (`env/src/config/settings.rs:87,114`), so the down-arrow's own
//! `on_press_maybe(if 0 < self.sub_dir_depth_limit {...} else
//! {None})` (`general_settings/view.rs:75-81`) is `None` at this
//! fixture's starting state - and, empirically, a `design::control`
//! with no `on_press` at all is not a Tab stop here, unlike a
//! control that merely has one *conditionally* unavailable action
//! (Cache delete keeps its own stop while disabled). Only the up-arrow
//! counts, not two controls - the index this file now uses is the
//! *measured* one, not the hand-counted one.

use super::*;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Font, Size};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

type Renderer = iced_test::renderer::Renderer;

/// Mirrors `tab_stop_inventory::build`/`enter_key_activation::build`
/// exactly (see either module's own doc comment).
fn build<'a>(
    element: impl Into<iced::Element<'a, Message, iced::Theme, Renderer>>,
    size: Size,
) -> (Renderer, UserInterface<'a, Message, iced::Theme, Renderer>) {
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

    let mut renderer = iced_test::futures::futures::executor::block_on(Renderer::new(
        default_font,
        settings.default_text_size,
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create new headless renderer");

    let raw = UserInterface::build(
        element,
        size,
        user_interface::Cache::default(),
        &mut renderer,
    );

    (renderer, raw)
}

fn redraw(renderer: &mut Renderer, raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>) {
    let _ = raw.update(
        &[iced_test::core::Event::Window(
            iced_test::core::window::Event::RedrawRequested(iced_test::core::time::Instant::now()),
        )],
        iced_test::core::mouse::Cursor::Unavailable,
        renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );
}

/// Counts every Tab stop in traversal order, the same order
/// `tab_stop_inventory.rs`'s own `Inventory` visits - used here only to
/// cross-check the hand-counted slider index (see this file's own doc
/// comment) against the real tree, every run.
struct StopCount {
    total: usize,
}

impl Operation<()> for StopCount {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, _state: &mut dyn Focusable) {
        self.total += 1;
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

/// Acts: focuses exactly the stop at `target` (by position in traversal
/// order) and un-focuses every other one, the same shape
/// `snora_interaction::zones::Act` uses to land F6 - except the target
/// here is fixed in advance, not computed from a first "Look" pass,
/// since the slider has no `Id` to look for.
struct FocusAt {
    target: usize,
    current: usize,
    hit: bool,
}

impl Operation<()> for FocusAt {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if self.current == self.target {
            state.focus();
            self.hit = true;
        } else {
            state.unfocus();
        }
        self.current += 1;
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

/// `general_settings::message::Message` (the slider's own `on_change`
/// callback's real type) is not nameable from `app`'s tests - `tab` is
/// a private module of `settings_dialog` (`settings_dialog.rs`'s `mod
/// tab;`, no `pub`), the same situation `enter_key_activation.rs`
/// documents for `FileSystemSettingsTabMessage`'s inner type. `Message`
/// still derives `Debug` all the way down, though, so the real
/// published `f32` is readable from the formatted text without ever
/// naming the type - not a rendered UI label (the view's clipped
/// "0.8" text), but the enum's own carried value. Returns the parsed
/// `f32` so the assertion below compares numbers, not substrings.
fn published_similarity_threshold(messages: &[Message]) -> Option<f32> {
    const MARKER: &str = "SimilarityThresholdChanged(";
    messages.iter().find_map(|message| {
        let debug = format!("{message:?}");
        let start = debug.find(MARKER)? + MARKER.len();
        let end = debug[start..].find(')')? + start;
        debug[start..end].parse::<f32>().ok()
    })
}

#[test]
fn similarity_slider_left_arrow_moves_from_0_86_to_0_85() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("similarity-slider-left-arrow");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Settings;

    assert_eq!(
        app.settings.similarity_threshold, 0.86,
        "env::Settings::default()'s similarity_threshold (MIN_IMAGE_SIMILARITY, \
         env/src/similarity.rs) must still be 0.86, or this test's starting point \
         is already wrong"
    );

    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);
    redraw(&mut renderer, &mut raw);

    let mut counter = StopCount { total: 0 };
    raw.operate(&renderer, &mut counter);
    assert_eq!(
        counter.total, 15,
        "Settings (General tab) must still have exactly 15 Tab stops \
         (tab_stop_inventory.rs's settings_general_tab_has_stops) - the \
         hand-counted slider index below is only trustworthy while this holds"
    );

    // See this file's own doc comment: a full scan of every stop 0-14
    // (removed here, its result folded into that comment and into this
    // constant) found `SimilarityThresholdChanged` published only at
    // index 10, one earlier than the hand count - never 11.
    const SLIDER_INDEX: usize = 10;
    let mut focus_op = FocusAt {
        target: SLIDER_INDEX,
        current: 0,
        hit: false,
    };
    raw.operate(&renderer, &mut focus_op);
    assert!(
        focus_op.hit,
        "stop {SLIDER_INDEX} must exist to focus at all"
    );
    redraw(&mut renderer, &mut raw);

    let mut messages = Vec::new();
    let _ = raw.update(
        &[
            press_key(Key::Named(Named::ArrowLeft), None),
            release_key(Key::Named(Named::ArrowLeft)),
        ],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut messages,
    );
    eprintln!("=== ArrowLeft on the focused similarity slider -> {messages:?} ===");

    let published = published_similarity_threshold(&messages);
    assert_eq!(
        published,
        Some(0.85),
        "one Left on the focused similarity slider (starting at 0.86, step 0.01) \
         must publish SimilarityThresholdChanged(0.85) - got {messages:?}"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Handoff T102 §6.6 (0.71 §2, confirmed from `snora-interaction`'s own
/// `control.rs` doc comment: "the key is the control's, and it has
/// nothing to send: the key is captured, and nothing is published. An
/// arrow with nowhere to go: a slider at its end ..."): a Left arrow on
/// a slider already at its minimum is captured by the slider itself -
/// it publishes nothing, and (not tested by the raw `UserInterface`
/// harness this file already uses, which never reaches
/// `App::subscription`'s `iced::keyboard::listen()` at all) the key
/// never reaches arama's own collection-arrow routing
/// (`update/keyboard.rs`) either way, since a key `Control` captures is
/// never `event::Status::Ignored`. Same stop (index 10, `SLIDER_INDEX`
/// above), same 15-stop premise - only the starting value differs.
#[test]
fn similarity_slider_left_arrow_at_minimum_publishes_nothing() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("similarity-slider-left-arrow-minimum");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    // The slider's own range is 0.50..=1.00 (general_settings/view.rs) -
    // its minimum, not `Settings::default()`'s 0.86. Two things that do
    // *not* reach what the slider actually renders, tried and found
    // wanting while writing this test: setting
    // `app.settings.similarity_threshold` directly (the Settings
    // dialog, `app.settings_page`, owns its own separate copy, built
    // once at `App::new()` from whatever `Settings` was loaded then,
    // and never re-read from `app.settings` afterward); and sending
    // `Message::SettingsDialogMessage(settings_dialog::message::Message::
    // SimilarityThresholdChanged(0.50))` through `App::update` (that
    // flat, top-level variant is the *outgoing* echo
    // `GeneralSettingsTabMessage`'s own arm bubbles up for `app` to
    // persist - `SettingsDialog::update`'s own match answers it with
    // `Task::none()` on the way *in*; only
    // `GeneralSettingsTabMessage(general_settings::message::Message::
    // SimilarityThresholdChanged(v))` actually reaches
    // `general_settings.similarity_threshold`, and that inner type is
    // private to this crate, the same wall this file's own doc comment
    // already names for a different reason). What does work, the same
    // technique `layout_matrix.rs`'s own `run_matrix` uses to seed a
    // combination: write `similarity_threshold` into `settings.json`
    // *before* `App::new()` ever runs, through the same `ConfigManager`
    // production's own startup load uses - a real user's own saved
    // choice, not a shortcut around it.
    app_json_settings::ConfigManager::<arama_env::Settings>::new()
        .with_root_dir(&scratch)
        .save(&arama_env::Settings {
            similarity_threshold: 0.50,
            ..arama_env::Settings::default()
        })
        .expect("writing the scratch settings.json must not fail");

    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Settings;
    assert_eq!(
        app.settings.similarity_threshold, 0.50,
        "the scratch settings.json's similarity_threshold must have actually loaded, \
         or this test's starting point is already wrong"
    );

    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);
    redraw(&mut renderer, &mut raw);

    let mut counter = StopCount { total: 0 };
    raw.operate(&renderer, &mut counter);
    assert_eq!(
        counter.total, 15,
        "same 15-stop premise as this file's other test - only the starting value differs"
    );

    const SLIDER_INDEX: usize = 10;
    let mut focus_op = FocusAt {
        target: SLIDER_INDEX,
        current: 0,
        hit: false,
    };
    raw.operate(&renderer, &mut focus_op);
    assert!(
        focus_op.hit,
        "stop {SLIDER_INDEX} must exist to focus at all"
    );
    redraw(&mut renderer, &mut raw);

    let mut messages = Vec::new();
    let _ = raw.update(
        &[
            press_key(Key::Named(Named::ArrowLeft), None),
            release_key(Key::Named(Named::ArrowLeft)),
        ],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut messages,
    );
    eprintln!("=== ArrowLeft on the similarity slider at its minimum -> {messages:?} ===");

    assert_eq!(
        published_similarity_threshold(&messages),
        None,
        "a Left arrow on a slider already at its minimum must publish no \
         SimilarityThresholdChanged - got {messages:?}"
    );
    assert_eq!(
        app.settings.similarity_threshold, 0.50,
        "the slider's own starting value (loaded from the scratch settings.json \
         above, not re-read after the raw widget tree's own `update` just above - \
         that call never reaches `App::update` at all) is unaffected by the \
         captured Left arrow; this restates the premise for clarity"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
