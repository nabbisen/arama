//! T105 rework (review 206 R3): a Cache page row's per-row *Stop*
//! does not merely disable when pressed - the whole "caching... +
//! Stop" column it lives in is replaced by a plain timestamp `text()`
//! (`cache_page/view.rs`'s own `cached_at_col`), so the control
//! vanishes entirely. A replacement; the architect decided the
//! successor: the *Filter by path* field - explicitly **not** the
//! row's own *Clear*, which deletes (handoff §10's rule, restated by
//! review 206 R3: "never to one that deletes").
//!
//! `StopRequest` is published directly by the row's own `on_press`
//! (unlike *Prune*, there is no `Internal` + `Task::done` hop here),
//! so `handle_cache_page_message`'s `Event::StopRequest` arm is the
//! one real `update` call this test needs to run
//! (`crate::core::test_support::run_focus_task`, review 206 R2,
//! shared across every branch of this crate's tests).
//!
//! `CacheActivity::Indexing` is entered directly
//! (`app.cache_activity.begin_indexing`, `pub(crate)`) rather than
//! through the real async indexing pipeline - this fix is about where
//! focus lands once Stop is pressed, not about the pipeline itself,
//! already covered elsewhere (`update/cache/tests/cancellation*.rs`).
//! `app.cache_page.run_started` inserts the matching placeholder row
//! so the Stop control actually renders (`is_running` needs a row
//! whose `dir_path` matches `CacheActivity::Indexing`'s own path) -
//! both given the same, deliberately nonexistent path, so `run_
//! started`'s own `canonicalize().unwrap_or(dir)` fallback leaves it
//! unchanged and the two stay equal.
//!
//! Run first against unmodified `main` (before this task's changes)
//! to confirm this fails there because no focus action is returned
//! at all - see the review package's evidence for the exact failure
//! message.

use std::path::PathBuf;

use arama_ui_main::views::cache_page::{self, CachePage};
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Font, clipboard, mouse};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

use crate::core::test_support::{focused_id, redraw, run_focus_task};
use crate::core::{ARAMA_DATA_HOME_TEST_LOCK, App, NavPage, message::Message};

type Renderer = iced_test::renderer::Renderer;

fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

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
fn stop_pressed_focuses_the_filter_field() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch =
        std::env::temp_dir().join(format!("arama-t105-stop-focus-{}", std::process::id()));
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Cache;

    // A deliberately nonexistent path - `canonicalize()` fails for it,
    // so `run_started`'s own `.unwrap_or(dir)` fallback leaves it
    // unchanged, matching `CacheActivity::Indexing`'s own copy below
    // exactly (both given the same `PathBuf`).
    let indexing_path = PathBuf::from("/nonexistent-t105-stop-fixture");
    app.cache_page.run_started(indexing_path.clone());
    app.cache_activity
        .begin_indexing(indexing_path.clone(), 1)
        .expect("a fresh App's CacheActivity starts Idle");

    let mut renderer = headless_renderer();
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    // Stop has no stable id of its own to focus-check by (handoff
    // §10: a test locating its own starting point by Tab-order
    // position is not the same as a production fix naming one), so it
    // is located empirically here - trying each Tab stop in turn and
    // keeping the first whose Enter press publishes `StopRequest` -
    // rather than a guessed, hand-counted index that silently drifts
    // whenever an earlier stop is added, removed, or disabled.
    let mut pressed = None;
    for position in 0..16usize {
        let mut focus_at = FocusAt {
            target: position,
            current: 0,
            hit: false,
        };
        raw.operate(&renderer, &mut focus_at);
        if !focus_at.hit {
            break;
        }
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
        if messages.iter().any(|m| {
            matches!(
                m,
                Message::CachePageMessage(cache_page::message::Message::Event(
                    cache_page::message::Event::StopRequest
                ))
            )
        }) {
            eprintln!("=== Enter on Tab stop {position} (Stop) -> {messages:?} ===");
            pressed = messages.into_iter().find(|m| {
                matches!(
                    m,
                    Message::CachePageMessage(cache_page::message::Message::Event(
                        cache_page::message::Event::StopRequest
                    ))
                )
            });
            break;
        }
    }
    let pressed = pressed.expect(
        "no Tab stop's Enter press published Event::StopRequest - the running row's Stop must \
         be reachable while Indexing",
    );

    // `raw`/`element` above borrow `app` immutably for their own
    // lifetime - carry only the `Cache` forward and rebuild a fresh
    // widget tree from `app`'s own new state after the real
    // `update()` call, exactly the way the real runtime would show
    // the next frame before running a `Task`'s own operations against
    // it (the same restructuring `prune_focuses_target_field.rs`
    // needed for the same reason).
    let cache = raw.into_cache();
    let task = app.update(pressed);
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        cache,
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);
    let _ = run_focus_task(task, &mut renderer, &mut raw);

    let found = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus after running StopRequest's own returned Task -> {found:?} (expected \
         Some({:?})) ===",
        CachePage::FILTER_INPUT_ID
    );
    assert_eq!(
        found,
        Some(Id::from(CachePage::FILTER_INPUT_ID)),
        "T105 (review 206 R3, R2): StopRequest's own handler ends Indexing, which makes the \
         row's Stop column vanish entirely - a replacement; that handler must return a Task \
         that focuses the Filter by path field explicitly, in the same update - and actually \
         running that real Task must land focus there. On unmodified main this handler \
         returns no focus action at all. Found {found:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
