//! T105 rework (review 206 R2): one shared place for every
//! "replacement" test in this crate that must prove the real
//! `Task<Message>` an `update()` call returns is what moves focus -
//! not a stand-in `operation::focus` applied by hand to the post-press
//! frame, which would pass even if `update()` returned `Task::none()`.
//! The `arama-ui-main` copy of `arama-ui-widgets`'s own `test_
//! support.rs` (the same idea, not reachable across the crate
//! boundary).

use std::path::PathBuf;

use iced_runtime::Action;
use iced_runtime::futures::futures::StreamExt;
use iced_runtime::futures::futures::executor::block_on;
use iced_test::core::widget::operation::Outcome;
use iced_test::core::{clipboard, mouse, time, window};
use iced_test::runtime::UserInterface;

pub(crate) type Renderer = iced_test::renderer::Renderer;

/// A scratch `ARAMA_DATA_HOME` directory, named for the test and this
/// process - never the real home, the same convention `app/src/core/
/// tests.rs`'s own `scratch_data_home` uses (private to that crate;
/// this is this crate's own copy of the same idea).
pub(crate) fn scratch_data_home(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("arama-ui-main-t105-{}-{label}", std::process::id()))
}

fn redraw<Message>(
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

/// Runs `task` to completion (review 206 R2): collects its stream
/// (`iced_runtime::task::into_stream`, public in 0.14.0), and for
/// every `Action::Widget` it yields, actually runs that operation
/// against `raw` - the same thing the real `iced` runtime does with
/// whatever `Task` `update()` returns. `task` producing no stream at
/// all (`Task::none()`) returns an empty list, having moved nothing.
/// Redraws once more afterward, so a caller can read focus immediately
/// with its own `focused_id`-style probe.
pub(crate) fn run_focus_task<Message: 'static>(
    task: iced::Task<Message>,
    renderer: &mut Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Vec<Message> {
    let outputs = run_focus_task_no_redraw(task, renderer, raw);
    redraw(renderer, raw);
    outputs
}

/// The same as [`run_focus_task`], minus its own trailing redraw
/// (review 206 round 2, R7) - see `app`'s own copy of this function
/// (`app/src/core/test_support.rs`) for the full account of why a test
/// reproducing the stale-focus race must skip every redraw between the
/// view that first disables a control and the view that re-enables it.
pub(crate) fn run_focus_task_no_redraw<Message: 'static>(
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
                    // chaining; this harness must do the same.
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
