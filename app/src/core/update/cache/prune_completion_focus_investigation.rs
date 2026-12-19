//! T105 rework (review 206, round 2 investigation): a real-window capture
//! of *Prune* (see the review package's evidence) showed the ring
//! settling back on **Prune itself** after the prune work finished and
//! Prune re-enabled - not on the *Target* field, even though `prune_
//! focuses_target_field.rs` passes. That test only runs the `Task`
//! returned by `handle_cache_page_message`'s own `Event::PruneRequest`
//! arm (the batch that disables Prune and focuses Target) and then
//! *discards* the `CachePruneFinished` message that `prune_task`'s own
//! real completion republishes (`let _ = run_focus_task(...)`), so it
//! never exercises what happens once Prune becomes enabled again.
//!
//! This file drains that whole cascade for real - the same technique,
//! one step further: `app.update(CachePruneFinished(..))` actually runs,
//! on the exact widget tree the Prune-disabling `Task`'s own `focus(..)`
//! operation was applied to, with **no extra redraw inserted** between
//! the press landing and the completion arriving - the worst case a real
//! compositor can produce if `prune_task`'s own async work (tiny test
//! fixture, no real cache on disk) resolves before any frame ever
//! renders the intermediate "Pruning, Prune disabled" state on its own.
//!
//! Root cause read from `snora-interaction-0.69.0/src/control.rs`
//! (`Control::operate`, `Control::update`): a disabled control is
//! skipped entirely by `operate()` (`if self.on_press.is_some() { ...
//! operation.focusable(...) }` - never called when `None`), so iced's
//! generic `focus(id)` operation - which unfocuses every *other*
//! reachable focusable control it visits - never reaches a disabled one
//! to unfocus it. The control's own stale `is_focused` only clears via
//! `update()`'s own explicit check (`if !enabled && state.is_focused { ..
//! }`), which needs a real `Event` dispatched to the tree *while it is
//! still disabled*. If the control re-enables before that ever happens,
//! its leftover `is_focused == true` survives into the re-enabled frame
//! unexamined - a stale flag, not a focus request granted.
//!
//! **What this file actually found, run for real:** draining the whole
//! cascade this way - including `CachePruneFinished` - still passes
//! headlessly: `all_focused` reports exactly the Target field, nothing
//! else. The harness's own established convention (rebuild the tree,
//! then dispatch a real `redraw()` event, *then* run the next `Task`'s
//! operations - the same sequence every other test in this file's
//! sibling modules uses) gives Prune's `update()` a chance to run its
//! own stale-focus-clearing check (`if !enabled && state.is_focused {
//! .. }`) while it is still disabled, every single time, because this
//! harness is fully synchronous: nothing here can ever skip straight
//! from "disabled" to "re-enabled" without an event landing in between.
//!
//! A real compositor's actual async executor is not bound by that
//! guarantee - a `prune_task` that resolves fast enough (a tiny test
//! fixture; no real cache on disk) can have its completion message
//! processed, re-enabling Prune, before the windowing system has ever
//! delivered so much as one `RedrawRequested` to the still-disabled
//! frame. That gap cannot be reproduced synchronously; only a real
//! window can show whether it actually opens in practice (the review
//! package's own real-window evidence is what answers that, not this
//! file). **This file does not confirm the real-window symptom** - it
//! rules out one candidate explanation (something simply wrong in how
//! the cascade resolves) and narrows the live one down to this specific
//! async-timing gap in snora's own documented self-heal path.
//!
//! **A real-window capture (the review package's own evidence) confirmed
//! the symptom exactly as this analysis predicts**: on a tiny fixture
//! cache, a capture taken *immediately* after Enter (before any settle)
//! already shows the "Cache prune complete" toast **and** both the
//! Target field's own coloured border **and** Prune's own ring, at
//! once - a second, settled capture (+3s) shows the identical double
//! focus, unchanged, confirming it does not self-heal. `handle_cache_
//! prune_finished` (`app/src/core/update/cache.rs`) now re-issues
//! `focus(PRUNE_TARGET_INPUT_ID)` a second time, from this handler
//! itself - by the time its own `Task` is built, `finish_pruning()` has
//! already committed, so this operation is always applied to a tree
//! that already reflects Prune's true, settled state: still disabled
//! (nothing to unfocus) or freshly re-enabled (and then visited, and
//! explicitly unfocused, by this very operation). A follow-up real
//! capture (same package) confirms the ring now stays on Target only.
//!
//! **Known residual risk, not hidden:** this second `focus` call fires
//! unconditionally whenever a prune completes, with no way to tell
//! "the user is still where the press left them" from "the user has
//! since moved on". For a prune slow enough to be visibly asynchronous
//! (a large real cache, not this tiny fixture), a user who tabs or
//! clicks elsewhere during that window could have focus pulled back to
//! Target once the prune finishes. Weighed against a confirmed,
//! reproducible, user-visible double-focus bug that a tiny/typical
//! prune hits essentially every time, this trade was judged worth
//! making - but it is exactly the kind of thing to flag, not quietly
//! ship: see the review package's own write-up for the architect.

use arama_ui_main::views::cache_page::{self, CachePage, message::Internal};
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Font, clipboard, mouse};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

use crate::core::test_support::{redraw, run_focus_task};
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

/// Every focusable widget currently reporting `is_focused() == true` -
/// unlike `test_support::focused_id` (which keeps only the *last* one in
/// tree order, silently hiding a second one), this is exactly the probe
/// needed to tell "focus moved" apart from "focus is now on two controls
/// at once", which is what a stale, never-unfocused control looks like.
struct AllFocused {
    found: Vec<Option<Id>>,
}

impl Operation<()> for AllFocused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }
    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.found.push(id.cloned());
        }
    }
    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn all_focused(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Vec<Option<Id>> {
    let mut probe = AllFocused { found: Vec::new() };
    raw.operate(renderer, &mut probe);
    probe.found
}

#[test]
fn prune_completion_leaves_exactly_the_target_field_focused() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = std::env::temp_dir().join(format!(
        "arama-t105-prune-completion-focus-{}",
        std::process::id()
    ));
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Cache;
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
    assert!(
        chained.iter().any(|m| matches!(
            m,
            Message::CachePageMessage(cache_page::message::Message::Event(
                cache_page::message::Event::PruneRequest(_)
            ))
        )),
        "PrunePressed must republish Event::PruneRequest - got {chained:?}"
    );

    // Drain the ENTIRE cascade, including `CachePruneFinished` - this is
    // the one difference from `prune_focuses_target_field.rs`, which
    // discards it (`let _ = run_focus_task(...)`). Every output message
    // this produces, at every step, is fed back through `app.update`
    // until none remain, exactly as the real runtime would - nothing is
    // thrown away.
    let mut pending = chained;
    while let Some(message) = pending.pop() {
        eprintln!("=== draining: {message:?} ===");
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
        let more = run_focus_task(task, &mut renderer, &mut raw);
        eprintln!("=== produced -> {more:?} ===");
        pending.extend(more);
    }

    let focused = all_focused(&renderer, &mut raw);
    eprintln!("=== every focused widget after the full cascade -> {focused:?} ===");
    assert_eq!(
        focused,
        vec![Some(Id::from(CachePage::PRUNE_TARGET_INPUT_ID))],
        "T105 (review 206 round 2 investigation): once Prune's own completion \
         (CachePruneFinished) has actually run - not merely been produced and discarded - \
         exactly the Target field must be focused, and nothing else (in particular, not Prune \
         itself, re-enabled with a stale leftover focus flag `operate()` never had a chance to \
         clear while it was disabled). Found {focused:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
