//! T102 round 2 (review 207, R3): the toast's own dismiss control is
//! reachable by keyboard - just at the very end of Tab order, not
//! unreachable as the two earlier GUI-session Tab walks (which never
//! got that far before the ~15s toast expired) seemed to suggest.
//! Confirmed against snora's own source: toasts render in the last
//! layer (`snora-0.74.0/src/render.rs`, layer 7), Tab only reaches them
//! after everything else ("dialog, then sheet, then toasts",
//! `snora-0.74.0/src/keyboard.rs:242`), and a toast is in no F6 zone
//! (`keyboard.rs:126`) - so it is always the very last stop on whatever
//! page shows one, never found by cycling through a page's own zones.
//!
//! **Revised from this round's first attempt**: that attempt tried to
//! prove this by actually simulating Tab/Shift+Tab key presses and
//! checking for a published `ToastDismiss` - both tests failed with an
//! empty message list, no matter how many Tabs. The reason is a known,
//! already-documented limit of this exact test harness, not a bug in
//! the toast or in arama's own code: `tier_2_f6_moves_focus_zone_through_real_app_update`'s
//! own removal note (`tests.rs`) explains that `sequential_focus`
//! (what a real Tab press runs) returns an opaque `iced::Task` whose
//! effect is a widget `Operation` - only a real, running `iced` program
//! ever applies that `Task`. `iced_test::Simulator`/`UserInterface::update`
//! dispatch raw `iced::Event`s through the widget tree's own `on_event`,
//! a narrower path that never runs a `Task`'s `Operation` to completion.
//! A Tab *keypress* therefore cannot be proven to move focus in-process,
//! here or anywhere else in this codebase (confirmed: no other test
//! file drives a real Tab keypress for this reason) - only a real,
//! running window can (the GUI-session redo below).
//!
//! What a headless test *can* prove, and what this file proves instead:
//! the toast's own dismiss control is the **last entry** in
//! `Operation::focusable`'s own traversal order - the same order Tab
//! moves through (`tab_stop_inventory.rs`'s own documented premise,
//! unaffected by whether the Task that walks it can run here) - and
//! that activating that exact control (by click, the one activation
//! path this harness can run to completion) publishes `ToastDismiss`.
//! Together: whatever stop Tab reaches last on this page is this
//! control, and reaching it is enough to dismiss the toast. The actual
//! keypress-driven walk (forward past the footer, and backward from the
//! rail's first item) is confirmed in the real-window redo (README
//! "Round 2" -> R3) instead, the same split `tier_2_f6_moves_focus_zone_through_real_app_update`'s
//! own replacement already uses elsewhere in this file.

use super::*;
use iced_test::Simulator;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome};
use iced_test::core::{Event, Font, Rectangle, Size, window};
use iced_test::runtime::{UserInterface, user_interface};

type Renderer = iced_test::renderer::Renderer;

/// The toast's own close mark, in every build (snora RFC-139) - "×",
/// never Lucide's `X` (confirmed directly in
/// `snora-0.74.0/tests/toast_close_button.rs`'s own `GLYPH` constant,
/// same reasoning: test-local, not worth a public item in snora just to
/// carry a glyph for a test's convenience).
const TOAST_CLOSE_GLYPH: &str = "×";

/// Every focus target in Tab order, with its bounds - the same
/// technique `control_width_matrix.rs`'s `WidthProbe` uses for pairing
/// text with the focusable it belongs to, trimmed to just what this
/// file needs (`Operation::focusable`, visited in the same order Tab
/// moves through; snora's own `sequential_focus` never reorders after).
struct Inventory {
    stops: Vec<(Option<Id>, Rectangle)>,
}

impl<T> Operation<T> for Inventory {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn Focusable) {
        self.stops.push((id.cloned(), bounds));
    }

    fn finish(&self) -> Outcome<T> {
        Outcome::None
    }
}

fn build_and_inventory(app: &App, size: Size) -> Vec<(Option<Id>, Rectangle)> {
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

    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        size,
        user_interface::Cache::default(),
        &mut renderer,
    );

    let _ = raw.update(
        &[Event::Window(window::Event::RedrawRequested(
            iced_test::core::time::Instant::now(),
        ))],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );

    let mut op = Inventory { stops: Vec::new() };
    raw.operate(&renderer, &mut operation::black_box::<Message, _>(&mut op));
    op.stops
}

/// One transient toast, on the Cache page, with its footer visible -
/// the state both this test and the real-window redo (README §Round 2)
/// use.
fn app_with_one_toast() -> App {
    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Cache;
    app.push_success_toast(
        "Prune complete",
        "Removed entries for folders that no longer exist.",
    );
    app
}

#[test]
fn the_toast_dismiss_control_is_the_last_tab_stop_and_activating_it_dismisses_the_toast() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("t102-r3-toast-last-stop");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let size = Size::new(1280.0, 720.0);
    let app = app_with_one_toast();

    // (1) Position: the close glyph's own bounds, found independently
    // via `Simulator::find` (the same lookup R1's own test and snora's
    // own `toast_close_button.rs` both use), must sit inside the very
    // last entry `Operation::focusable` reports - the same traversal
    // order Tab moves through. Not equality: `focusable`'s bounds are
    // the button's own focus/pointer target (snora's WCAG 2.5.8 floor,
    // 24x24 - `MIN_TARGET` in snora's own `toast_close_button.rs`),
    // strictly larger than the glyph's own text ink inside it (measured
    // here at 12.375x23.4) - the same target-vs-ink distinction that
    // file's own `close_button_target_is_exactly_the_floor` documents.
    let stops = build_and_inventory(&app, size);
    assert!(
        stops.len() >= 2,
        "the Cache page with one toast shown must have at least the rail plus the \
         toast's own dismiss control as stops - found {}",
        stops.len()
    );
    let last_stop_bounds = stops.last().expect("checked len() >= 2 above").1;

    let element = app.view();
    let mut simulator: Simulator<Message> = Simulator::with_size(App::settings(), size, element);
    let glyph_bounds = simulator
        .find(TOAST_CLOSE_GLYPH)
        .expect("the toast's own close glyph is rendered")
        .bounds();
    let contains = last_stop_bounds.x <= glyph_bounds.x
        && last_stop_bounds.y <= glyph_bounds.y
        && last_stop_bounds.x + last_stop_bounds.width >= glyph_bounds.x + glyph_bounds.width
        && last_stop_bounds.y + last_stop_bounds.height >= glyph_bounds.y + glyph_bounds.height;
    assert!(
        contains,
        "the last entry in Tab order ({last_stop_bounds:?}) must contain the toast's own \
         dismiss control's close glyph ({glyph_bounds:?}) - if it does not, something else \
         (not the toast) is the real last Tab stop"
    );

    // (2) Activation: clicking that same control publishes
    // `ToastDismiss` - confirms reaching this stop (by whatever means -
    // a real Tab walk, per the real-window redo) actually dismisses the
    // toast, not just that it is focusable.
    let element = app.view();
    let mut simulator: Simulator<Message> = Simulator::with_size(App::settings(), size, element);
    let _ = simulator.click(TOAST_CLOSE_GLYPH);
    let messages: Vec<Message> = simulator.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::ToastDismiss(_))),
        "clicking the toast's own close glyph must publish `Message::ToastDismiss` - got {messages:?}"
    );

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
