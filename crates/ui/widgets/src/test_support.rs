//! T105 rework (review 206 R2, R6): one shared place for every
//! "replacement" test in this crate that must prove the real
//! `Task<Message>` an `update()` call returns is what moves focus -
//! not a stand-in `operation::focus` applied by hand to the post-press
//! frame, which would pass even if `update()` returned `Task::none()`.
//!
//! Also holds the one `ARAMA_DATA_HOME` isolation lock this crate's
//! tests share - `settings_dialog/tab/file_system_settings/tests.rs`
//! used to keep its own, file-local lock with a comment noting there
//! was "no existing `ARAMA_DATA_HOME`-mutating test to share a lock
//! with" in this crate; that stopped being true the moment a second
//! one (the media-focus-dialog history test, below) needed the same
//! isolation - two separate `Mutex`es would not have blocked each
//! other, letting both tests race the same process-global environment
//! variable. One lock, here, shared by every such test in this crate.

use std::path::PathBuf;
use std::sync::Mutex;

use iced_runtime::Action;
use iced_runtime::futures::futures::StreamExt;
use iced_runtime::futures::futures::executor::block_on;
use iced_test::core::widget::operation::Outcome;
use iced_test::core::{clipboard, mouse, time, window};
use iced_test::runtime::UserInterface;

pub(crate) type Renderer = iced_test::renderer::Renderer;

/// Shared by every test in this crate that isolates `ARAMA_DATA_HOME` -
/// see the module doc comment above for why one lock, not one per file.
pub(crate) static DATA_HOME_TEST_LOCK: Mutex<()> = Mutex::new(());

/// A scratch `ARAMA_DATA_HOME` directory, named for the test and this
/// process - never the real home, same convention as `app/src/core/
/// tests.rs`'s own `scratch_data_home` (private to that crate; this is
/// this crate's own copy of the same idea, not reachable from there).
pub(crate) fn scratch_data_home(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "arama-ui-widgets-t105-{}-{label}",
        std::process::id()
    ))
}

/// Redraws `raw` once against `renderer` - the same one-frame settle
/// every headless test in this crate already does by hand; shared here
/// only because [`run_focus_task`] needs it internally too.
pub(crate) fn redraw<Message>(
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
/// (`iced_runtime::task::into_stream`, public in 0.14.0), and for every
/// `Action::Widget` it yields, actually runs that operation against
/// `raw` - the same thing the real `iced` runtime does with whatever
/// `Task` `update()` returns. `Action::Output` values (a chained
/// message the real runtime would feed back into another `update()`
/// call) are collected and returned, in order, rather than silently
/// dropped - a caller that needs to follow such a chain can dispatch
/// them itself. `task` producing no stream at all (`Task::none()`)
/// returns an empty list, having moved nothing.
///
/// Redraws once more afterward, so a caller can read focus immediately
/// with its own `focused_id`-style probe.
pub(crate) fn run_focus_task<Message: 'static>(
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
    redraw(renderer, raw);
    outputs
}
