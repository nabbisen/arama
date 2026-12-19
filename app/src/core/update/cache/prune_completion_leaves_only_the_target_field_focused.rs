//! T105 rework (review 206 round 2/R7): reproduces, headlessly, the
//! stale-focus bug round 2's own real-window capture found in *Prune*.
//! Renamed from `prune_completion_focus_investigation.rs` (review 206,
//! R7's own instruction) now that it actually reproduces the bug
//! rather than only ruling out a cascade-handling mistake.
//!
//! **Why the earlier version of this file could not catch it.** It
//! always redrew (`crate::core::test_support::redraw`) between
//! rebuilding the tree with Prune disabled and running the next
//! `Task`'s operations - and a `RedrawRequested` event is exactly what
//! gives `Control::update`'s own self-heal check
//! (`snora-interaction-0.69.0/src/control.rs`: `if !enabled &&
//! state.is_focused { state.is_focused = false; .. }`) a chance to run
//! *while Prune is still disabled*. This harness is fully synchronous,
//! so that redraw always happened before `CachePruneFinished` could
//! ever arrive - nothing here could skip straight from "disabled" to
//! "re-enabled" without an event landing in between, which is exactly
//! what a real compositor's own async executor is not bound to
//! guarantee (a `prune_task` resolving before even one `RedrawRequested`
//! reaches the still-disabled frame).
//!
//! This file removes exactly that one redraw -
//! `crate::core::test_support::run_focus_task_no_redraw` in place of
//! `run_focus_task` for the one step between the press disabling Prune
//! and `CachePruneFinished` being delivered - and nothing else, so the
//! self-heal check never gets the chance it always had before. Every
//! other redraw (locating the control to press, and the one after the
//! very first, harmless `Internal::PrunePressed` → `Event::
//! PruneRequest` hop, which touches no focus state at all) is
//! unchanged.
//!
//! **What this reproduces.** On `f02611e` (round 2's own, wrong, fix -
//! see `arama_ui_main::core::focus`'s own doc comment and `handle_cache_prune_finished`'s
//! for why it is wrong), `handle_cache_prune_finished` re-issues
//! `focus(PRUNE_TARGET_INPUT_ID)`. Applied to a tree where Prune's own
//! stale `is_focused` was never cleared (never visited by the first,
//! press-time `focus(Target)` call either, for the same reason: Prune
//! was already disabled by the time *that* operation ran), this second
//! `focus` call's own generic behaviour (it unfocuses every *other*
//! focusable it actually visits) still reaches and clears Prune, since
//! Prune reports again once re-enabled - **but only because nothing
//! else was ever explicitly focused in between**. The moment anything
//! else legitimately holds focus by the time the completion arrives
//! (the scenario this file's own second case adds), the old fix's
//! unconditional `focus(Target)` call steals it right back - the exact
//! defect review 206 round 2 named. `unfocus_stale`'s own fix never
//! moves focus anywhere, so it cannot have that failure mode: it only
//! ever clears Prune's own id.
//!
//! **Confirmed empirically, not just reasoned through**: temporarily
//! restoring round 2's own `focus(PRUNE_TARGET_INPUT_ID)` in
//! `handle_cache_prune_finished` and rerunning this file reproduces
//! exactly that split -
//! `prune_completion_leaves_only_the_target_field_focused` still
//! passes (nothing else was ever focused in between, so the old fix's
//! own generic unfocus-every-other-visited-focusable behaviour still
//! clears Prune), while
//! `prune_completion_does_not_steal_focus_back_from_a_control_the_user_moved_to`
//! fails, reporting focus pulled back onto Target instead of staying
//! on the filter field - the old fix's real defect. So the first case
//! alone does not discriminate old from new code the way a literal
//! reading of "renamed test must fail on `f02611e`" would suggest;
//! the second case is the one that actually does, and is the one that
//! matters, since it is the one review 206 round 2 named.

use arama_ui_main::views::cache_page::{self, CachePage, message::Internal};
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Font, clipboard, mouse};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

use crate::core::test_support::{redraw, run_focus_task, run_focus_task_no_redraw};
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
/// unlike `test_support::focused_id` (which keeps only the *last* one
/// in tree order, silently hiding a second one), this is exactly the
/// probe needed to tell "focus moved" apart from "focus is now on two
/// controls at once", which is what a stale, never-unfocused control
/// looks like.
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

/// Locates and presses Prune by Tab position (it has no stable id to
/// focus-check by in a test that must find it before pressing it -
/// `handoff §10`'s own ban is on a *production* fix naming a control by
/// position, not on a test locating its own starting point this way;
/// `prune_focuses_target_field.rs` already established this). Returns
/// the published `Internal::PrunePressed` message and the `raw` left
/// positioned right after the press, not yet rebuilt.
fn press_prune(
    renderer: &mut Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Message {
    let mut pressed = None;
    for position in 0..16usize {
        let mut focus_at = FocusAt {
            target: position,
            current: 0,
            hit: false,
        };
        raw.operate(renderer, &mut focus_at);
        if !focus_at.hit {
            break;
        }
        redraw(renderer, raw);

        let mut messages = Vec::new();
        let _ = raw.update(
            &[
                press_key(Key::Named(Named::Enter), None),
                release_key(Key::Named(Named::Enter)),
            ],
            mouse::Cursor::Unavailable,
            renderer,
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
    pressed.expect(
        "no Tab stop's Enter press published Internal::PrunePressed - Prune must be reachable \
         and enabled once a valid target is set and the page is idle",
    )
}

fn set_up(label: &str) -> (App, std::path::PathBuf) {
    let scratch = std::env::temp_dir().join(format!(
        "arama-t105-prune-completion-focus-{label}-{}",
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
    (app, scratch)
}

/// The scenario review 206 round 2/R7 asks for exactly: rebuild with
/// Prune disabled, run its own `Task` with **no redraw or other event
/// in between**, deliver `CachePruneFinished` the instant it is
/// produced (same discipline), rebuild with Prune enabled, and check
/// that exactly the Target field is focused - not Target *and* Prune
/// both.
#[test]
fn prune_completion_leaves_only_the_target_field_focused() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let (mut app, scratch) = set_up("solo");

    let mut renderer = headless_renderer();
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    let pressed = press_prune(&mut renderer, &mut raw);

    // `Internal::PrunePressed` itself touches no focus state at all
    // (it only republishes `Event::PruneRequest`) - this hop's own
    // redraw is harmless, unlike every step from here on.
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
    let event_request = chained
        .into_iter()
        .find(|m| {
            matches!(
                m,
                Message::CachePageMessage(cache_page::message::Message::Event(
                    cache_page::message::Event::PruneRequest(_)
                ))
            )
        })
        .expect("PrunePressed must republish Event::PruneRequest");

    // --- the critical window: Prune disables itself right here, and
    // nothing from this point on may redraw or dispatch any other
    // event until `CachePruneFinished` has actually been delivered and
    // the view rebuilt with Prune re-enabled. ---
    let cache = raw.into_cache();
    let disabling_task = app.update(event_request);
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        cache,
        &mut renderer,
    );
    // No redraw here - see this file's own doc comment for why.
    let produced = run_focus_task_no_redraw(disabling_task, &mut renderer, &mut raw);
    let completion = produced
        .into_iter()
        .find(|m| matches!(m, Message::CachePruneFinished(_)))
        .expect(
            "the batched prune_task must run to completion inside run_focus_task_no_redraw \
             and republish CachePruneFinished - got nothing",
        );

    let cache = raw.into_cache();
    let completion_task = app.update(completion);
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        cache,
        &mut renderer,
    );
    // Still no redraw - this is the view Prune re-enables in, and the
    // one the fix's own unfocus-by-id operation (or the old, wrong
    // re-focus-Target operation) is applied to.
    let _ = run_focus_task_no_redraw(completion_task, &mut renderer, &mut raw);

    let focused = all_focused(&renderer, &mut raw);
    eprintln!("=== every focused widget after the full cascade -> {focused:?} ===");
    assert_eq!(
        focused,
        vec![Some(Id::from(CachePage::PRUNE_TARGET_INPUT_ID))],
        "T105 (review 206 round 2, R7): once Prune's own completion has actually run, with no \
         redraw ever given a chance to self-heal Prune's stale focus while it was disabled, \
         exactly the Target field must be focused - not Target and Prune both. Found \
         {focused:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// The scenario the old, wrong fix (`focus(Target)` re-issued from
/// `handle_cache_prune_finished`) cannot pass, and `unfocus_stale`
/// can: the user tabs away from Target to somewhere else entirely
/// *while the prune is still running* - still inside the same critical
/// window, still with no redraw - and the completion arrives after
/// that. Focus must stay exactly where the user left it (the filter
/// field), never get yanked back to Target, and Prune's own stale flag
/// must still not show focused alongside it.
#[test]
fn prune_completion_does_not_steal_focus_back_from_a_control_the_user_moved_to() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let (mut app, scratch) = set_up("moved-on");

    let mut renderer = headless_renderer();
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    let pressed = press_prune(&mut renderer, &mut raw);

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
    let event_request = chained
        .into_iter()
        .find(|m| {
            matches!(
                m,
                Message::CachePageMessage(cache_page::message::Message::Event(
                    cache_page::message::Event::PruneRequest(_)
                ))
            )
        })
        .expect("PrunePressed must republish Event::PruneRequest");

    let cache = raw.into_cache();
    let disabling_task = app.update(event_request);
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        cache,
        &mut renderer,
    );
    // No redraw: Prune disables here, and the press above already
    // focused Target via the Task we are about to drain. Drain only
    // the batch's non-widget output (the eventual `CachePruneFinished`)
    // without yet applying its own `focus(Target)` operation's effect
    // via a redraw - then, standing in for "the user tabs away while
    // the prune is still running", explicitly move focus to the filter
    // field, the same way a real Tab press would, before the
    // completion is ever delivered.
    let produced = run_focus_task_no_redraw(disabling_task, &mut renderer, &mut raw);
    raw.operate(
        &renderer,
        &mut iced_test::core::widget::operation::focusable::focus::<()>(Id::from(
            CachePage::FILTER_INPUT_ID,
        )),
    );
    let completion = produced
        .into_iter()
        .find(|m| matches!(m, Message::CachePruneFinished(_)))
        .expect("the batched prune_task must republish CachePruneFinished");

    let cache = raw.into_cache();
    let completion_task = app.update(completion);
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        cache,
        &mut renderer,
    );
    let _ = run_focus_task_no_redraw(completion_task, &mut renderer, &mut raw);

    let focused = all_focused(&renderer, &mut raw);
    eprintln!("=== every focused widget after moving on, then completion -> {focused:?} ===");
    assert_eq!(
        focused,
        vec![Some(Id::from(CachePage::FILTER_INPUT_ID))],
        "T105 (review 206 round 2, R7): once the user has moved focus to the filter field \
         while the prune was still running, Prune's own completion must leave it there - never \
         yank focus back to Target (the old, wrong fix's own failure mode), and never leave \
         Prune's own stale flag set alongside it either. Found {focused:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
