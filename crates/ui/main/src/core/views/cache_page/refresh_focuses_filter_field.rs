//! T105 rework (review 206 R3): the Cache page's *Refresh* button
//! (next to *Filter by path*) disables itself the instant it is
//! pressed - `update.rs`'s own `Internal::RefreshPressed` arm calls
//! `load_task`, which sets `self.busy = true` synchronously, in this
//! same `update` (`view.rs`'s own `on_press_maybe(if self.busy { None
//! } ...)`), before the async table reload it starts even returns.
//! Unlike Cache page *Prune*/*Stop* (fixed in `app/src/core/update/
//! cache.rs` - their own disabling happens at the App level, through
//! `CacheActivity`), Refresh's own disabling is entirely local to this
//! page, so its fix lives here too, in `arama-ui-main`.
//!
//! The architect decided the successor (review 206 R3's table): the
//! *Filter by path* field.
//!
//! Technique: `iced_test`'s `UserInterface` built directly from
//! `CachePage::view()` - the same "focus by position (Refresh has no
//! id of its own to focus-check by - locating a test's own starting
//! point this way is not the same as a production fix naming one,
//! `filter_clear_focuses_filter_field.rs`'s own doc comment), press,
//! then run the real returned `Task`" technique review 206 R2
//! established - `crate::test_support::run_focus_task` (shared by
//! every such test in this crate) actually runs the `Task` `update()`
//! returns, including the batched real table reload, which is why
//! this needs the same `ARAMA_DATA_HOME` isolation every such test
//! that reaches real cache I/O needs (`crate::test_support::
//! scratch_data_home`) - it fails gracefully against a cache that does
//! not exist there (`load_rows`' own `Result`-returning shape),
//! leaving `self.busy` true and `self.load_error` set, which does not
//! matter here: this test is only about where focus lands.
//!
//! Run first against unmodified `main` (before this task's changes -
//! no id on either text field, `RefreshPressed` returning only
//! `self.load_task()`) to confirm this fails there because no focus
//! action is returned at all - see the review package's evidence for
//! the exact failure message.

use iced::Size;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Font, clipboard, mouse, time, window};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

use super::{
    CachePage,
    message::{Internal, Message},
};
use crate::test_support::{run_focus_task, scratch_data_home};

type Renderer = iced_test::renderer::Renderer;

const WINDOW: Size = Size::new(900.0, 700.0);

fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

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

/// Focuses the Tab stop at `target` (0-based), the same `FocusAt`
/// shape `filter_clear_focuses_filter_field.rs`'s own test already
/// uses for the gallery's X, for the same reason: Refresh has no
/// stable id of its own to focus-check by.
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
fn refresh_pressed_focuses_the_filter_field() {
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("refresh-focuses-filter-field");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    // `CachePage::default()`: idle, empty rows, empty prune target (so
    // Prune is disabled, not a Tab stop) - the Tab order with a fresh
    // page is: dir input (0), Cache button (1, `cache_this_dir_
    // enabled` is true while idle with no run active), prune-target
    // input (2, Prune itself is disabled and so not a stop), filter
    // input (3), Refresh (4, enabled while `!self.busy`, the default).
    let mut cache_page = CachePage::default();
    const REFRESH_BUTTON_STOP: usize = 4;

    let mut renderer = headless_renderer();
    let element = cache_page.view(true, None, None);
    let mut raw = UserInterface::build(
        element,
        WINDOW,
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    let mut focus_at = FocusAt {
        target: REFRESH_BUTTON_STOP,
        current: 0,
        hit: false,
    };
    raw.operate(&renderer, &mut focus_at);
    assert!(
        focus_at.hit,
        "Refresh (stop {REFRESH_BUTTON_STOP}) must exist to focus at all"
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
    eprintln!("=== Enter on the focused Refresh button -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::Internal(Internal::RefreshPressed))),
        "pressing the focused Refresh button must publish Internal::RefreshPressed - got \
         {messages:?}"
    );
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::Internal(Internal::RefreshPressed)))
        .expect("asserted present above");

    let cache = raw.into_cache();
    let task = cache_page.update(message);

    let element = cache_page.view(true, None, None);
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let _ = run_focus_task(task, &mut renderer, &mut raw);
    let found = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus after running Refresh's own returned Task -> {found:?} (expected \
         Some({:?})) ===",
        CachePage::FILTER_INPUT_ID
    );
    assert_eq!(
        found,
        Some(Id::from(CachePage::FILTER_INPUT_ID)),
        "T105 (review 206 R3, R2): Refresh disables itself once `self.busy` is set - a \
         replacement; `update.rs` must return a Task that focuses the Filter by path field \
         explicitly instead, in the same update - and actually running that real Task must \
         land focus there. On unmodified main, `RefreshPressed` returns only `self.load_task\
         ()`, no focus action at all. Found {found:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
