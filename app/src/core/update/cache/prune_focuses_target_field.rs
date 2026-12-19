//! T105 rework (review 206 R3): the Cache page's *Prune* disables
//! itself the instant it is pressed - not inside `CachePage::update`
//! itself (`Internal::PrunePressed` there only republishes `Event::
//! PruneRequest`, via `Task::done`), but one step later, at the App
//! level, when `handle_cache_page_message`'s own `Event::PruneRequest`
//! arm calls `self.cache_activity.begin_pruning()` - `cache_page/
//! view.rs`'s own `prune_enabled` reads `idle`, derived from
//! `CacheActivity` every frame, so that is what actually removes
//! Prune's Tab stop. A replacement; the architect decided the
//! successor: the *Target* field.
//!
//! Technique: a real `App`, pressing Prune for real through the
//! headless UI (`iced_test`) - Prune has no stable id of its own to
//! focus-check by (handoff §10: locating a test's own starting point
//! by Tab-order position is not the same as a production fix naming
//! one, `filter_clear_focuses_filter_field.rs`'s own doc comment), so
//! it is reached the same way. The press itself only republishes
//! `Event::PruneRequest` (`Task::done`, a message the real runtime
//! would feed back into another `App::update` call before the next
//! redraw) - `crate::core::test_support::run_focus_task` (review 206
//! R2, shared across every branch of this crate's tests) follows that
//! chain explicitly: it is run once on the first `Task` to collect the
//! republished message, then again on the `Task` `handle_cache_page_
//! message` returns for that message, which is the one this fix
//! actually touches. Isolated under a scratch `ARAMA_DATA_HOME` (this
//! file's own, the `prune_task`/reload halves of that second `Task` do
//! real - here, nonexistent - cache I/O and fail gracefully, which
//! does not matter: this test is only about where focus lands.
//!
//! Run first against unmodified `main` (before this task's changes)
//! to confirm this fails there because no focus action is returned
//! at all - see the review package's evidence for the exact failure
//! message.

use arama_ui_main::views::cache_page::{self, CachePage, message::Internal};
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
fn prune_pressed_focuses_the_target_field() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch =
        std::env::temp_dir().join(format!("arama-t105-prune-focus-{}", std::process::id()));
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Cache;
    // A valid one-off byte target, so Prune is a Tab stop at all
    // (`prune_enabled`: idle && the target parses).
    let _ = app.update(Message::CachePageMessage(
        cache_page::message::Message::Internal(Internal::PruneTargetInput("5".to_owned())),
    ));

    let mut renderer = headless_renderer();
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    // Prune has no stable id of its own to focus-check by (handoff
    // §10: a test locating its own starting point by Tab-order
    // position is not the same as a production fix naming one), so it
    // is located empirically here - trying each Tab stop in turn and
    // keeping the first whose Enter press publishes `PrunePressed` -
    // rather than a guessed, hand-counted index that silently drifts
    // whenever an earlier stop is added or removed.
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
                Message::CachePageMessage(cache_page::message::Message::Internal(
                    Internal::PrunePressed
                ))
            )
        }) {
            eprintln!("=== Enter on Tab stop {position} (Prune) -> {messages:?} ===");
            pressed = messages.into_iter().find(|m| {
                matches!(
                    m,
                    Message::CachePageMessage(cache_page::message::Message::Internal(
                        Internal::PrunePressed
                    ))
                )
            });
            break;
        }
    }
    let pressed = pressed.expect(
        "no Tab stop's Enter press published Internal::PrunePressed - Prune must be reachable \
         and enabled once a valid target is set and the page is idle",
    );

    // `raw`/`element` above borrow `app` immutably for their own
    // lifetime - carry only the `Cache` forward (as every other such
    // test in this crate already does, e.g. `folder_tree_toggle_
    // keeps_focus.rs`) and rebuild a fresh widget tree from `app`'s
    // own new state after each real `update()` call, exactly the way
    // the real runtime would show the next frame before running a
    // `Task`'s own operations against it.
    let cache = raw.into_cache();
    let first_task = app.update(pressed);
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        cache,
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);
    let chained = run_focus_task(first_task, &mut renderer, &mut raw);
    eprintln!("=== PrunePressed's own Task republishes -> {chained:?} ===");
    assert!(
        chained.iter().any(|m| matches!(
            m,
            Message::CachePageMessage(cache_page::message::Message::Event(
                cache_page::message::Event::PruneRequest(_)
            ))
        )),
        "PrunePressed must republish Event::PruneRequest (Task::done, CachePage::update's own \
         Internal::PrunePressed arm) - got {chained:?}"
    );

    for message in chained {
        let cache = raw.into_cache();
        let task = app.update(message);
        let element = app.view();
        raw = UserInterface::build(
            element,
            iced::Size::new(1280.0, 720.0),
            cache,
            &mut renderer,
        );
        redraw(&mut renderer, &mut raw);
        let _ = run_focus_task(task, &mut renderer, &mut raw);
    }

    let found = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus after running PruneRequest's own returned Task -> {found:?} (expected \
         Some({:?})) ===",
        CachePage::PRUNE_TARGET_INPUT_ID
    );
    assert_eq!(
        found,
        Some(Id::from(CachePage::PRUNE_TARGET_INPUT_ID)),
        "T105 (review 206 R3, R2): begin_pruning() (handle_cache_page_message's own Event::\
         PruneRequest arm) is what disables Prune - a replacement; that handler must return a \
         Task that focuses the Target field explicitly, in the same update - and actually \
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
