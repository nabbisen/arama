//! T105 rework (review 206 R2): one shared place for every
//! "replacement" test in this crate that must prove the real
//! `Task<Message>` `App::update` returns is what moves focus - not a
//! stand-in `operation::focus` applied by hand to the post-press
//! frame, which would pass even if `update()` returned `Task::none()`.
//! Reachable from every test module in this crate regardless of which
//! branch it lives under (`core::tests::*`, `core::update::cache::
//! tests::*`, `core::update::ffmpeg::*`) via `crate::core::test_
//! support`, the same way `ARAMA_DATA_HOME_TEST_LOCK` already is.

use iced_runtime::Action;
use iced_runtime::futures::futures::StreamExt;
use iced_runtime::futures::futures::executor::block_on;
use iced_test::core::Rectangle;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{clipboard, mouse, time, window};
use iced_test::runtime::UserInterface;

use super::message::Message;

pub(crate) type Renderer = iced_test::renderer::Renderer;

pub(crate) fn redraw(
    renderer: &mut Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) {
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

/// Read-only: the `Id` of whichever focus target (if any) currently
/// holds focus.
pub(crate) fn focused_id(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Option<Id> {
    let mut probe = FocusedId { found: None };
    raw.operate(renderer, &mut probe);
    probe.found
}

/// Runs `task` to completion (review 206 R2): collects its stream
/// (`iced_runtime::task::into_stream`, public in 0.14.0), and for
/// every `Action::Widget` it yields, actually runs that operation
/// against `raw` - the same thing the real `iced` runtime does with
/// whatever `Task` `App::update` returns. Every `Action::Output`
/// value (a chained message, such as the `Task::done` Cache page's
/// own `Internal::PrunePressed` republishes as `Event::PruneRequest`)
/// is collected and returned, in order, rather than silently dropped,
/// so a caller that needs to follow such a chain can dispatch it
/// through `App::update` itself and call this again on the result.
///
/// Redraws once more afterward, so a caller can read focus immediately
/// with [`focused_id`].
pub(crate) fn run_focus_task(
    task: iced::Task<Message>,
    renderer: &mut Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Vec<Message> {
    let outputs = run_focus_task_no_redraw(task, renderer, raw);
    redraw(renderer, raw);
    outputs
}

/// The same as [`run_focus_task`], minus its own trailing redraw
/// (review 206 round 2, R7): every ordinary test wants that redraw, so
/// it can read focus right away - but a test reproducing the stale-
/// focus race itself must *not* get one, anywhere between the view
/// that first disables a control and the view that re-enables it,
/// because a `RedrawRequested` event is exactly what gives
/// `Control::update`'s own self-heal check a chance to run while the
/// control is still disabled, which is what makes the race impossible
/// to reproduce synchronously in the first place (see this crate's own
/// `update::cache::prune_completion_leaves_only_the_target_field_
/// focused` for the full account). Note that running the task's own
/// `Action::Widget` operations here is not itself an `Event` - only
/// `redraw`'s `raw.update(..)` call is - so skipping just the trailing
/// redraw is enough; nothing else in this function needs to change.
pub(crate) fn run_focus_task_no_redraw(
    task: iced::Task<Message>,
    renderer: &mut Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Vec<Message> {
    let mut outputs = Vec::new();
    if let Some(mut stream) = iced_runtime::task::into_stream(task) {
        block_on(async {
            while let Some(action) = stream.next().await {
                match action {
                    // T105 rework (review 206 round 4/R11): an
                    // `Operation` can ask to be followed by another one
                    // (`Outcome::Chain`, e.g. `focus_if_unclaimed`'s own
                    // count-then-decide shape) - the real `iced_winit`
                    // shell loops `operate()`/`finish()` until it stops
                    // chaining (`iced_winit-0.14.0/src/lib.rs`'s own
                    // `Action::Widget` handling); this harness must do
                    // the same, or a chained operation's second phase
                    // never actually runs.
                    Action::Widget(mut operation) => loop {
                        raw.operate(renderer, &mut *operation);
                        match operation.finish() {
                            Outcome::None | Outcome::Some(()) => break,
                            Outcome::Chain(next) => operation = next,
                        }
                    },
                    Action::Output(message) => outputs.push(message),
                    _ => {}
                }
            }
        });
    }
    outputs
}
