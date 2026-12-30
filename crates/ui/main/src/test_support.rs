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

/// T110 (handoff §7): collects every `Target::Text` in `element`'s own
/// rendered tree - the `arama-ui-main` copy of `arama-ui-widgets`'s own
/// `test_support::collect_text` (not reachable across the crate
/// boundary; that function's own doc comment gives the full history).
struct CollectAllText {
    collected: std::sync::Arc<std::sync::Mutex<Vec<iced_test::selector::Target>>>,
}

impl iced_test::Selector for CollectAllText {
    type Output = ();

    fn select(&mut self, candidate: iced_test::selector::Candidate<'_>) -> Option<Self::Output> {
        if matches!(candidate, iced_test::selector::Candidate::Text { .. }) {
            self.collected
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(iced_test::selector::Target::from(candidate));
        }
        None
    }

    fn description(&self) -> String {
        "collect every Target::Text in the tree".to_owned()
    }
}

pub(crate) fn collect_text<'a, M: Clone + 'a>(
    element: impl Into<iced::Element<'a, M, iced::Theme, iced::Renderer>>,
) -> Vec<String> {
    let collected = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let selector = CollectAllText {
        collected: collected.clone(),
    };
    let mut simulator = iced_test::Simulator::new(element.into());
    let _ = simulator.find(selector);
    std::sync::Arc::try_unwrap(collected)
        .expect("no other reference survives Simulator::find")
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .into_iter()
        .filter_map(|target| match target {
            iced_test::selector::Target::Text { content, .. } => Some(content),
            _ => None,
        })
        .collect()
}

/// T110 (handoff §7, §15): a real `.snapshot()` - `update(RedrawRequested)`
/// then an actual `draw()` pass through the headless renderer, not
/// just `layout()` - the `arama-ui-main` copy of `arama-ui-widgets`'s
/// own `test_support::draws_without_panicking` (that function's own
/// doc comment gives the full reasoning for why a real draw, not a
/// layout, is what this needs to call).
pub(crate) fn draws_without_panicking<'a, M: Clone + 'a>(
    element: impl Into<iced::Element<'a, M, iced::Theme, iced::Renderer>>,
) {
    let mut simulator = iced_test::Simulator::new(element.into());
    let _ = simulator
        .snapshot(&arama_theme::iced_theme())
        .expect("draw a snapshot through the headless renderer without panicking");
}

/// T110 (handoff §7): runs `task` to completion on a fresh
/// current-thread Tokio runtime and returns every `Action::Output`
/// message it produces, in order - for a test that only needs a
/// `Task`'s own result (`media_preview::store`'s decode tasks), with
/// no widget tree and no `Operation` to drive at all. The `arama-ui-
/// main` copy of `arama-ui-widgets`'s own `run_task_for_test` (review
/// 209, R4's own reasoning: `spawn_blocking` needs a real Tokio
/// runtime's blocking pool wherever a `Task` that might contain one is
/// driven to completion, and `run_focus_task`/`run_focus_task_no_
/// redraw` above use `iced_runtime::futures::futures::executor::
/// block_on` instead, which is not one).
pub(crate) fn run_task_for_test<Message: Send + 'static>(
    task: iced::Task<Message>,
) -> Vec<Message> {
    let mut outputs = Vec::new();
    if let Some(mut stream) = iced_runtime::task::into_stream(task) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("build a current-thread Tokio runtime for a headless Task run");
        runtime.block_on(async {
            while let Some(action) = stream.next().await {
                if let Action::Output(message) = action {
                    outputs.push(message);
                }
            }
        });
    }
    outputs
}
