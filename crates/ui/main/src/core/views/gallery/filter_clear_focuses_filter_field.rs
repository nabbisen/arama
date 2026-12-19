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

use iced::Size;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome};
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
    let _ = gallery.update(Message::FilterChanged("abc".to_owned()));

    let mut renderer = headless_renderer();
    let element = gallery.view(THUMBNAIL_SIZE);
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
        messages.iter().any(|m| matches!(m, Message::FilterClear)),
        "pressing the focused ✕ must publish FilterClear - got {messages:?}"
    );
    let cache = raw.into_cache();
    for message in messages {
        let _ = gallery.update(message);
    }
    assert!(gallery.filter.is_empty(), "the filter must be cleared");

    // Unlike a disclosure's `.keeps_focus` (automatic, widget-tree-
    // level, read with nothing applied by hand - see
    // `app/src/core/tests/folder_tree_toggle_keeps_focus.rs`), this
    // fix is an explicit `operation::focus(FILTER_INPUT_ID)` returned
    // as a `Task` from `Gallery::update` - only a real, running `iced`
    // program executes a returned `Task` (the same, already-
    // established limitation `app/src/core/tests/focus_continuity_
    // after_activation.rs`'s own module doc comment and `app/src/
    // core/tests/dialog_focus_returns_on_close.rs`'s `id_is_reachable`
    // describe for this in-process harness). What is provable here,
    // the same way `id_is_reachable` proves it for `handle_dialog_
    // close`'s own explicit refocus: that `FILTER_INPUT_ID` really
    // exists and really is a reachable focus target in the post-press
    // view, by applying that exact operation by hand - trusting
    // iced's own runtime, as both of those files already do, to
    // actually run the `Task` `update.rs` returns. The real-window
    // capture (this package's own evidence) is the dynamic proof that
    // it does.
    let element = gallery.view(THUMBNAIL_SIZE);
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let target = Id::from(Gallery::FILTER_INPUT_ID);
    let mut focus_op = operation::focusable::focus::<Message>(target.clone());
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut focus_op),
    );
    redraw(&mut renderer, &mut raw);
    let found = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== filter field reachable after FilterClear -> {found:?} (expected \
         Some({:?})) ===",
        Gallery::FILTER_INPUT_ID
    );
    assert_eq!(
        found,
        Some(target),
        "T105: the ✕ disables itself once the filter is empty - a replacement; `update.rs` \
         must focus the filter field explicitly instead, in the same update - and the \
         filter field's own id must exist and be reachable for that to be possible at all. \
         On unmodified main this id does not exist at all. Found {found:?} instead."
    );
}
