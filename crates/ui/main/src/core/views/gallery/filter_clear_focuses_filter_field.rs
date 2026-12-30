//! T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`, handoff T105
//! §6.2, §7): the filter row's ✕ disables itself once the filter is
//! cleared (`view.rs`'s `on_press_maybe(filter_active.then_some(..))`),
//! which makes it a replacement, not a disclosure (`.keeps_focus` would
//! do nothing for a control with no handler, handoff §10). `update.rs`
//! must focus the filter field (`Gallery::FILTER_INPUT_ID`) explicitly
//! instead, in the same `update` that clears the filter.
//!
//! Technique: `iced_test`'s `UserInterface` built directly from
//! `Gallery::view()` (this crate, `arama-ui-main`, owns the fix per
//! handoff §11) - focus by id (`operation::focusable::focus`, the same
//! primitive `app/src/core/tests/enter_key_activation.rs` uses for
//! `Cache delete`), then read focus after the next frame with nothing
//! applied by hand, exactly `app/src/core/tests/focus_continuity_
//! after_activation.rs`'s own pattern, generalized to read by id.
//!
//! Run first against unmodified `main` (`view.rs`/`update.rs` before
//! this task's changes - no `FILTER_INPUT_ID` at all, `FilterClear`
//! returning `Task::none()`) to confirm this fails there - see the
//! review package's evidence for the exact failure message.
//!
//! T105 rework (review 206 R2): this used to apply a stand-in
//! `operation::focusable::focus(FILTER_INPUT_ID)` to the post-press
//! frame by hand and check that it lands - which only proves the
//! successor id exists and is reachable, not that `update()` actually
//! returns a `Task` that moves focus there (`Task::none()` would have
//! passed the old check too). `crate::test_support::run_focus_task`
//! (shared by every such test in this crate) now runs the real `Task`
//! `FilterClear`'s own `update()` call returns, so this fails on
//! unmodified `main` because that call returns `Task::none()` there,
//! not because `FILTER_INPUT_ID` is unreachable.

use iced::Size;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Font, clipboard, mouse, time, window};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

use super::{Gallery, message::Message};

type Renderer = iced_test::renderer::Renderer;

/// `ICED_TEST_BACKEND` (`.cargo/config.toml`: `tiny-skia`), the same
/// reasoning `view/tests.rs`'s own `headless_renderer` gives.
fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

const THUMBNAIL_SIZE: u16 = 100;
const WINDOW: Size = Size::new(800.0, 600.0);

fn redraw(renderer: &mut Renderer, raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>) {
    let _ = raw.update(
        &[iced_test::core::Event::Window(
            window::Event::RedrawRequested(time::Instant::now()),
        )],
        mouse::Cursor::Unavailable,
        renderer,
        &mut clipboard::Null,
        &mut Vec::new(),
    );
}

struct FocusedId {
    found: Option<Id>,
}

impl Operation<()> for FocusedId {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.found = id.cloned();
        }
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn focused_id(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Option<Id> {
    let mut probe = FocusedId { found: None };
    raw.operate(renderer, &mut probe);
    probe.found
}

#[test]
fn clearing_the_filter_focuses_the_filter_field() {
    let mut gallery = Gallery::new();
    // A non-empty filter so the ✕ is enabled (`filter_active`) -
    // `view.rs`'s own condition for the control to be a Tab stop at
    // all.
    let _ = gallery.update(Message::FilterChanged {
        filter: "abc".to_owned(),
        thumbnail_size: THUMBNAIL_SIZE,
        window_scale_factor: 1.0,
    });

    let mut renderer = headless_renderer();
    let element = gallery.view(THUMBNAIL_SIZE, 1.0);
    let mut raw = UserInterface::build(
        element,
        WINDOW,
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    // The ✕ itself has no stable id of its own (it only ever publishes
    // `FilterClear`) - focused by position instead (`FocusAt`, the
    // same shape `similarity_slider_left_arrow.rs`/`focus_continuity_
    // after_activation.rs` already use): stop 0 is the filter field,
    // stop 1 is ✕ (`view.rs`'s own `filter_row![text_input, control,
    // text]` order), for an empty gallery with no thumbnail grid
    // stops. The *filter field*'s own id (`FILTER_INPUT_ID`) is what
    // this test actually asserts focus lands on afterward - a stable
    // id, not a position (handoff §10).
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

    const CLEAR_BUTTON_STOP: usize = 1;
    let mut focus_at = FocusAt {
        target: CLEAR_BUTTON_STOP,
        current: 0,
        hit: false,
    };
    raw.operate(&renderer, &mut focus_at);
    assert!(
        focus_at.hit,
        "the ✕ (stop {CLEAR_BUTTON_STOP}) must exist to focus at all"
    );
    redraw(&mut renderer, &mut raw);

    let mut messages = Vec::new();
    let _ = raw.update(
        &[
            press_key(Key::Named(Named::Enter), None),
            release_key(Key::Named(Named::Enter)),
        ],
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    eprintln!("=== Enter on the focused ✕ -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::FilterClear { .. })),
        "pressing the focused ✕ must publish FilterClear - got {messages:?}"
    );
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::FilterClear { .. }))
        .expect("asserted present above");

    // `raw`/`element` above borrow `gallery` immutably for their own
    // lifetime - carry only the `Cache` forward and rebuild a fresh
    // widget tree from `gallery`'s own new state after the real
    // `update()` call, exactly the way the real runtime would show
    // the next frame before running a `Task`'s own operations against
    // it (review 206 R2: `crate::test_support::run_focus_task` is
    // what actually runs that real `Task`, rather than hand-applying
    // a stand-in focus operation to the post-press frame).
    let cache = raw.into_cache();
    let task = gallery.update(message);
    assert!(gallery.filter.is_empty(), "the filter must be cleared");

    let element = gallery.view(THUMBNAIL_SIZE, 1.0);
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);
    let _ = crate::test_support::run_focus_task(task, &mut renderer, &mut raw);

    let target = Id::from(Gallery::FILTER_INPUT_ID);
    let found = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus after running FilterClear's own returned Task -> {found:?} (expected \
         Some({:?})) ===",
        Gallery::FILTER_INPUT_ID
    );
    assert_eq!(
        found,
        Some(target),
        "T105 (review 206 R2): the ✕ disables itself once the filter is empty - a \
         replacement; `update.rs` must return a Task that focuses the filter field \
         explicitly instead, in the same update - and actually running that real Task must \
         land focus there. On unmodified main, FilterClear returns Task::none(), so nothing \
         is focused. Found {found:?} instead."
    );
}
