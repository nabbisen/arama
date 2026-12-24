//! Handoff T102 §6.6 (0.71 §2). First written against the wrong
//! premise: `snora-interaction`'s own `control.rs` doc comment names
//! "a radio group whose only option is already selected" as a case
//! where an arrow is captured and nothing is published - but that is a
//! radio group with exactly **one** option, with nowhere else to go at
//! all. The Locale radio group has **two** (`Locale::all() ==
//! [En, Ja]`), so a Left arrow at the first option is not that case -
//! running this test the first time found it is not captured at all:
//! it **wraps**, publishing `LocaleChanged(Locale::Ja)`, the same way
//! a multi-option radio group's Right arrow would wrap forward from
//! its last option. This now asserts that real, confirmed behavior
//! instead of the wrong assumption - a regression guard on the wrap
//! itself, since `similarity_slider_left_arrow.rs`'s own minimum test
//! covers the "captured, nothing published" case for a control that
//! actually has nowhere to go (a slider's end).
//!
//! Index 11: `similarity_slider_left_arrow.rs`'s own doc comment
//! records that a first run of that file's scan landed on this exact
//! stop, by this exact name ("a first run landed index 11 on the
//! *Locale* radio group instead"), one past the similarity slider's
//! own measured index 10 - not a second independent hand count of this
//! file's own.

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

/// Mirrors `similarity_slider_left_arrow::build` exactly (see that
/// module's own doc comment).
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

/// Mirrors `similarity_slider_left_arrow::StopCount` exactly.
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

/// Mirrors `similarity_slider_left_arrow::FocusAt` exactly.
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

#[test]
fn locale_radio_group_at_first_option_left_arrow_wraps_to_the_last_option() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("locale-radio-group-first-option-left-arrow");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Settings;
    assert_eq!(
        app.settings.locale,
        arama_i18n::Locale::En,
        "Settings::default()'s locale must still be Locale::all()'s own first entry \
         (Locale::En), or this test's starting point is already wrong"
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
         (tab_stop_inventory.rs's settings_general_tab_has_stops) - the index below \
         is only trustworthy while this holds"
    );

    const LOCALE_RADIO_GROUP_INDEX: usize = 11;
    let mut focus_op = FocusAt {
        target: LOCALE_RADIO_GROUP_INDEX,
        current: 0,
        hit: false,
    };
    raw.operate(&renderer, &mut focus_op);
    assert!(
        focus_op.hit,
        "stop {LOCALE_RADIO_GROUP_INDEX} must exist to focus at all"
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
    eprintln!("=== ArrowLeft on the Locale radio group at its first option -> {messages:?} ===");

    // Not matched structurally (as
    // `tree_row_click_does_not_press_wrapper.rs` does for its own
    // nested message type): the real message nests one level deeper
    // than a first attempt here assumed -
    // `SettingsDialogMessage(GeneralSettingsTabMessage(LocaleChanged(Ja)))`,
    // confirmed by the `eprintln!` just above - and
    // `general_settings::message::Message` (the middle layer) is
    // private to the `arama-ui-widgets` crate, the same wall this
    // file's own doc comment already names for a different reason
    // (`tab` is a private module of `settings_dialog`), so a pattern
    // cannot name it either. Read from `Message`'s own `Debug` text
    // instead, the same technique `published_similarity_threshold`
    // (`similarity_slider_left_arrow.rs`) uses for the same reason.
    let found_locale_changed_to_ja = messages
        .iter()
        .any(|m| format!("{m:?}").contains("LocaleChanged(Ja)"));
    assert!(
        found_locale_changed_to_ja,
        "a Left arrow on the Locale radio group, already at its first option (En), must \
         wrap to the last option (Ja), the same way a Right arrow would wrap forward \
         from the last - got {messages:?}"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
