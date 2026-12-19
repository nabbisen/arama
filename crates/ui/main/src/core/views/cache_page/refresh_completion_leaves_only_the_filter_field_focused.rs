//! T105 rework (review 206 round 2/R7): the `arama-ui-main` counterpart
//! of `app`'s own `update::cache::prune_completion_leaves_only_the_
//! target_field_focused` - same investigation, same fix shape, for
//! *Refresh* instead of *Prune*. See that file's own doc comment for
//! the full account of the bug and why the harness must skip every
//! redraw between the view that disables the pressed control and the
//! view that re-enables it, or the self-heal check inside `Control::
//! update` gets a chance to run that a real compositor's own async
//! executor does not reliably give it.
//!
//! Unlike *Prune* (App-level, `CacheActivity`), Refresh's own
//! disabling and re-enabling are both entirely local to `CachePage`
//! (`self.busy`), so this needs no whole `App` - the same `CachePage`-
//! only technique `refresh_focuses_filter_field.rs` already uses.
//!
//! **Confirmed empirically**: unlike Prune (which never had any
//! successor-focusing call at all before this round, so the "nobody
//! moved away" case alone does not discriminate old from new code -
//! see the `app`-side file's own note on this), Refresh had *no*
//! unfocus mechanism whatsoever before this fix - plain `Task::none()`
//! in both `RowsLoaded` arms. Temporarily restoring that and rerunning
//! this file fails *both* tests here: the plain case shows Filter
//! *and* Refresh focused together, and the "moved on" case shows
//! Refresh's own stale flag alongside the dir field the user moved
//! to. Both pass again once `unfocus_stale` is restored.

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
use crate::test_support::{run_focus_task_no_redraw, scratch_data_home};

type Renderer = iced_test::renderer::Renderer;

const WINDOW: Size = Size::new(900.0, 700.0);
const REFRESH_BUTTON_STOP: usize = 4;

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
/// see `app`'s own copy (`prune_completion_leaves_only_the_target_
/// field_focused.rs`) for why this, and not a last-one-wins probe, is
/// what this investigation needs.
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

fn press_refresh(
    renderer: &mut Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Message {
    let mut focus_at = FocusAt {
        target: REFRESH_BUTTON_STOP,
        current: 0,
        hit: false,
    };
    raw.operate(renderer, &mut focus_at);
    assert!(
        focus_at.hit,
        "Refresh (stop {REFRESH_BUTTON_STOP}) must exist to focus at all"
    );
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
    messages
        .into_iter()
        .find(|m| matches!(m, Message::Internal(Internal::RefreshPressed)))
        .expect("pressing the focused Refresh button must publish Internal::RefreshPressed")
}

#[test]
fn refresh_completion_leaves_only_the_filter_field_focused() {
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("refresh-completion-leaves-only-filter-focused");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut cache_page = CachePage::default();
    let mut renderer = headless_renderer();
    let element = cache_page.view(true, None, None);
    let mut raw = UserInterface::build(
        element,
        WINDOW,
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    let pressed = press_refresh(&mut renderer, &mut raw);

    // --- the critical window: Refresh disables itself (`self.busy =
    // true`, inside `load_task`) right here, and nothing from this
    // point on may redraw or dispatch any other event until `RowsLoaded`
    // has actually been delivered and the view rebuilt with Refresh
    // re-enabled. ---
    let cache = raw.into_cache();
    let disabling_task = cache_page.update(pressed);
    let element = cache_page.view(true, None, None);
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    // No redraw here - see this file's own doc comment for why.
    let produced = run_focus_task_no_redraw(disabling_task, &mut renderer, &mut raw);
    let rows_loaded = produced
        .into_iter()
        .find(|m| matches!(m, Message::Internal(Internal::RowsLoaded(_))))
        .expect(
            "the batched load_task must run to completion inside run_focus_task_no_redraw and \
             republish Internal::RowsLoaded - got nothing (it fails gracefully against a cache \
             that does not exist at this scratch ARAMA_DATA_HOME, which is fine - this test \
             only cares about where focus lands)",
        );

    let cache = raw.into_cache();
    let completion_task = cache_page.update(rows_loaded);
    let element = cache_page.view(true, None, None);
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    // Still no redraw - this is the view Refresh re-enables in, and the
    // one the fix's own unfocus-by-id operation is applied to.
    let _ = run_focus_task_no_redraw(completion_task, &mut renderer, &mut raw);

    let focused = all_focused(&renderer, &mut raw);
    eprintln!("=== every focused widget after the full cascade -> {focused:?} ===");
    assert_eq!(
        focused,
        vec![Some(Id::from(CachePage::FILTER_INPUT_ID))],
        "T105 (review 206 round 2, R7): once Refresh's own completion (RowsLoaded) has \
         actually run, with no redraw ever given a chance to self-heal Refresh's stale focus \
         while it was disabled, exactly the Filter by path field must be focused - not Filter \
         and Refresh both. Found {focused:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// The same "the user moved on" scenario `app`'s own Prune investigation
/// adds, for Refresh: tab away from the filter field to somewhere else
/// entirely while the reload is still running, still inside the same
/// critical window, before the completion arrives. Focus must stay
/// exactly where the user left it, never get yanked back to Filter.
#[test]
fn refresh_completion_does_not_steal_focus_back_from_a_control_the_user_moved_to() {
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("refresh-completion-does-not-steal-focus");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut cache_page = CachePage::default();
    let mut renderer = headless_renderer();
    let element = cache_page.view(true, None, None);
    let mut raw = UserInterface::build(
        element,
        WINDOW,
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    let pressed = press_refresh(&mut renderer, &mut raw);

    let cache = raw.into_cache();
    let disabling_task = cache_page.update(pressed);
    let element = cache_page.view(true, None, None);
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    let produced = run_focus_task_no_redraw(disabling_task, &mut renderer, &mut raw);
    // Stand in for "the user tabs away while the reload is still
    // running": move focus explicitly to the dir-input field (Tab stop
    // 0), the same way a real Tab press would, before the completion is
    // ever delivered.
    let mut move_away = FocusAt {
        target: 0,
        current: 0,
        hit: false,
    };
    raw.operate(&renderer, &mut move_away);
    assert!(move_away.hit, "Tab stop 0 (dir input) must exist");

    let rows_loaded = produced
        .into_iter()
        .find(|m| matches!(m, Message::Internal(Internal::RowsLoaded(_))))
        .expect("the batched load_task must republish Internal::RowsLoaded");

    let cache = raw.into_cache();
    let completion_task = cache_page.update(rows_loaded);
    let element = cache_page.view(true, None, None);
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    let _ = run_focus_task_no_redraw(completion_task, &mut renderer, &mut raw);

    let focused = all_focused(&renderer, &mut raw);
    eprintln!("=== every focused widget after moving on, then completion -> {focused:?} ===");
    assert_eq!(
        focused.len(),
        1,
        "T105 (review 206 round 2, R7): exactly one control must be focused after the user \
         moved on and the reload then completed - never Refresh's own stale flag showing \
         alongside wherever the user actually is. Found {focused:?} instead."
    );
    assert_ne!(
        focused[0],
        Some(Id::from(CachePage::FILTER_INPUT_ID)),
        "T105 (review 206 round 2, R7): focus must stay where the user moved it to, not get \
         yanked back to the filter field by Refresh's own completion. Found {focused:?} \
         instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
