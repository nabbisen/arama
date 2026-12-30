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

/// Builds a fresh current-thread Tokio runtime for one test-only
/// `Task` run (review 209, R4). Not shared/static: a current-thread
/// runtime's own `block_on` cannot be called concurrently from more
/// than one OS thread, and `cargo test` runs different tests on
/// different threads by default - a fresh, short-lived runtime per
/// call sidesteps that entirely, at the cost of rebuilding one every
/// time, which is cheap. This is what actually fixes R4's underlying
/// problem (not a special case in production code, as it was before
/// this review): `media_preview::store`'s own decode worker calls
/// `tokio::task::spawn_blocking` unconditionally now, which needs a
/// real Tokio runtime's own blocking pool to exist wherever a `Task`
/// that might contain one is actually driven to completion - exactly
/// what every caller of [`run_focus_task`] and
/// [`run_task_for_test`] does.
fn test_tokio_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build a current-thread Tokio runtime for a headless Task run")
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
        test_tokio_runtime().block_on(async {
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

/// Runs `task` to completion on a fresh current-thread Tokio runtime
/// and returns every `Action::Output` message it produces, in order -
/// for a test that only needs a `Task`'s own result (e.g.
/// `media_preview::store`'s own decode tasks, T110), with no widget
/// tree and no `Operation` to drive at all. Lighter than
/// [`run_focus_task`] for exactly that reason; the two share the same
/// Tokio-runtime fix (review 209, R4).
pub(crate) fn run_task_for_test<Message: Send + 'static>(
    task: iced::Task<Message>,
) -> Vec<Message> {
    let mut outputs = Vec::new();
    if let Some(mut stream) = iced_runtime::task::into_stream(task) {
        test_tokio_runtime().block_on(async {
            while let Some(action) = stream.next().await {
                if let Action::Output(message) = action {
                    outputs.push(message);
                }
            }
        });
    }
    outputs
}

/// T110 (handoff §7): collects every `Target::Text` in `element`'s own
/// rendered tree - shared by `media_focus_dialog`'s and
/// `similar_pairs_dialog`'s own tiny-skia panic tests, which both need
/// to confirm the right sentence is actually on screen, not only that
/// drawing it did not panic. Copied from `similar_pairs_dialog/view/
/// tests.rs`'s own pre-existing `collect_text`/`CollectAllText` (review
/// 161's `pair_list_score_text_matches_the_strip_score_text_for_the_
/// same_value`), moved here once a second caller needed the same
/// thing, rather than a second hand copy - `app/src/core/tests/
/// layout_probe.rs`'s own `find_all_text` stays a third, separate copy
/// (a different crate, which cannot see this one either way).
struct CollectAllText {
    collected: std::sync::Arc<Mutex<Vec<iced_test::selector::Target>>>,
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
    let collected = std::sync::Arc::new(Mutex::new(Vec::new()));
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
/// then an actual `draw()` pass through the headless renderer
/// (`ICED_TEST_BACKEND`, tiny-skia in this workspace's own
/// `.cargo/config.toml`) - not just a `layout()` call. iced #3554 item
/// 2's panic (`iced_tiny_skia-0.14.0/src/raster.rs`'s "Image should be
/// allocated") is a *draw*-time panic on a `Handle::from_path` whose
/// first decode already failed and was cached as absent; the point of
/// every test that calls this is that it no longer can, because
/// `media_preview::view::{compact, full}` never build a
/// `Handle::from_path` at all. If this ever panics again, the test
/// itself fails with that panic - there is nothing else this needs to
/// assert.
pub(crate) fn draws_without_panicking<'a, M: Clone + 'a>(
    element: impl Into<iced::Element<'a, M, iced::Theme, iced::Renderer>>,
) {
    let mut simulator = iced_test::Simulator::new(element.into());
    let _ = simulator
        .snapshot(&arama_theme::iced_theme())
        .expect("draw a snapshot through the headless renderer without panicking");
}
