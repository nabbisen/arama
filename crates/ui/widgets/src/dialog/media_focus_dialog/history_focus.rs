//! T105 rework (review 206 R3): the media-focus history ← → buttons
//! are structurally identical to Settings → General's *Sub dir depth*
//! arrows (`general_settings/tests.rs`'s own doc comment) - a clamped,
//! two-ended range where each end disables the control that reached
//! it. The architect decided the successor (review 206 R3's table):
//! the *other* arrow, exactly the same pattern as *Sub dir depth*.
//!
//! Technique: `iced_test`'s `UserInterface` built directly from
//! `MediaFocusDialog::view()` (this crate, `arama-ui-widgets`, owns
//! the fix per handoff §11) - the same "focus by id, read after the
//! next frame with nothing applied by hand" technique `general_
//! settings/tests.rs` uses for the disclosure cases, and review 206
//! R2's `run_focus_task` (shared, `crate::test_support`) for the
//! replacement cases, which actually runs the `Task` `update()`
//! returns rather than hand-applying a stand-in focus operation.
//!
//! A three-entry history (`history_index` 0, 1, 2) exercises every
//! transition at both ends:
//! - ← at index 2 -> 1: stays enabled (disclosure).
//! - ← at index 1 -> 0: disables itself (replacement; focuses →).
//! - → at index 0 -> 1: stays enabled (disclosure).
//! - → at index 1 -> 2: disables itself (replacement; focuses ←).
//!
//! Every `HistoryPrevious`/`HistoryNext` press also always returns a
//! `similar_media()` refetch `Task` (unrelated to this fix, already
//! existing behaviour) - the disclosure tests discard it unrun, the
//! same way `update/tests.rs`'s own existing tests already do for
//! every other message. The replacement tests run the *real*,
//! returned `Task` (which batches the refetch together with the new
//! focus action) via `run_focus_task`, under an isolated
//! `ARAMA_DATA_HOME` (`crate::test_support::scratch_data_home`) so
//! that `similar_media()`'s real cache read, which the batched `Task`
//! does also execute, never reaches outside a scratch directory - it
//! fails gracefully (`had_errors: true`, confirmed by reading
//! `similar_media.rs`) against a cache that does not exist there,
//! which is fine: this test is only about where focus lands.
//!
//! Run first against unmodified `main` (before this task's changes -
//! no ids, no `keeps_focus`, `update.rs` returning only the refetch
//! `Task`) to confirm the replacement tests fail there because no
//! focus action is returned at all - see the review package's
//! evidence for the exact failure messages.

use arama_env::cache_lookup_strategy::CacheLookupStrategy;
use iced::Size;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome, focusable};
use iced_test::core::{Font, clipboard, mouse, time, window};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

use super::MediaFocusDialog;
use super::message::Message;
use crate::test_support::{DATA_HOME_TEST_LOCK, scratch_data_home};

type Renderer = iced_test::renderer::Renderer;

fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

const WINDOW: Size = Size::new(800.0, 600.0);

fn build<'a>(
    element: impl Into<iced::Element<'a, Message, iced::Theme, Renderer>>,
    renderer: &mut Renderer,
) -> UserInterface<'a, Message, iced::Theme, Renderer> {
    UserInterface::build(element, WINDOW, user_interface::Cache::default(), renderer)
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

fn focused_id(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Option<Id> {
    let mut probe = FocusedId { found: None };
    raw.operate(renderer, &mut probe);
    probe.found
}

/// A dialog with a three-entry history, current index 2 (the last) -
/// a nonexistent path is fine (confirmed safe by `app/src/core/tests/
/// tab_stop_inventory.rs`'s own `media_focus_dialog_has_stops`, which
/// already builds and renders this view from a missing path). Pushing
/// the two extra entries goes through the real `update()` (`Message::
/// SimilarMediaItemDoubleClicked`) so `history`/`history_index` stay
/// consistent with each other, the same as the real app - its own
/// returned (real-cache-reading) `Task` is simply never run here,
/// exactly as `update/tests.rs`'s own existing tests already do for
/// every message whose `Task` this file does not care about.
fn dialog_with_three_entry_history() -> MediaFocusDialog {
    let mut dialog = MediaFocusDialog::new(
        std::path::PathBuf::from("/nonexistent-t105-history-fixture-0.png"),
        CacheLookupStrategy::default(),
        0.5,
        None,
    );
    let _ = dialog.update(Message::SimilarMediaItemDoubleClicked(
        "/nonexistent-t105-history-fixture-1.png".into(),
    ));
    let _ = dialog.update(Message::SimilarMediaItemDoubleClicked(
        "/nonexistent-t105-history-fixture-2.png".into(),
    ));
    dialog
}

/// Focuses `target_id`, taps Enter, and returns the messages the
/// widget tree published together with the `Cache` the caller must
/// carry into the next frame - the same shape `general_settings/
/// tests.rs`'s own `tap_enter_on_id` uses.
fn tap_enter_on_id(
    dialog: &MediaFocusDialog,
    target_id: &'static str,
) -> (Vec<Message>, Renderer, user_interface::Cache) {
    let mut renderer = headless_renderer();
    let element = dialog.view();
    let mut raw = build(element, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let mut focus_op = focusable::focus::<Message>(Id::from(target_id));
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut focus_op),
    );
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
    let cache = raw.into_cache();
    (messages, renderer, cache)
}

/// Disclosure cases: nothing applied by hand, nothing run - `.keeps_
/// focus` is the widget tree's own automatic mechanism, no `Task`
/// needs to run for it to take effect.
///
/// Only the carried-forward `Cache` - which is what actually holds the
/// diffing/focus bookkeeping `.keeps_focus` relies on - is reused for
/// the next frame; the `Renderer` passed in by the caller is dropped
/// in favour of a fresh one. Reusing the same `Renderer` would mean
/// looking up the dialog's own (deliberately nonexistent, so always
/// missing) current-item image's raster handle a second time, since a
/// disclosure test never changes `history_index` between frames - and
/// a second lookup of a handle whose first decode already failed is
/// `iced_tiny_skia`'s own "Image should be allocated" panic
/// (`raster.rs`), not a bug in this fix: the replacement cases below
/// never hit it only because their second frame shows a *different*
/// (still nonexistent, but not-yet-looked-up) path.
fn focused_id_after_next_frame(
    dialog: &MediaFocusDialog,
    renderer: Renderer,
    cache: user_interface::Cache,
) -> Option<Id> {
    drop(renderer);
    let mut renderer = headless_renderer();
    let element = dialog.view();
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);
    focused_id(&renderer, &mut raw)
}

/// Replacement cases (review 206 R2): `message` is applied to `dialog`
/// first, so the `Task` this returns is the real one the press
/// produced; `run_focus_task` (shared, `crate::test_support`) then
/// actually runs it - including the batched refetch, under the
/// isolated `ARAMA_DATA_HOME` the caller must already hold.
fn focus_after_running_task(
    dialog: &mut MediaFocusDialog,
    message: Message,
    mut renderer: Renderer,
    cache: user_interface::Cache,
) -> Option<Id> {
    let task = dialog.update(message);

    let element = dialog.view();
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let _ = crate::test_support::run_focus_task(task, &mut renderer, &mut raw);
    focused_id(&renderer, &mut raw)
}

#[test]
fn history_previous_at_index_2_keeps_focus_on_previous() {
    let dialog = dialog_with_three_entry_history();
    let (messages, renderer, cache) =
        tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_PREVIOUS_ID);
    eprintln!("=== Enter on ← at index 2 -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::HistoryPrevious)),
        "pressing ← at index 2 must publish HistoryPrevious - got {messages:?}"
    );

    let found = focused_id_after_next_frame(&dialog, renderer, cache);
    eprintln!(
        "=== focus after ← 2 -> 1, nothing applied -> {found:?} (expected Some(previous)) ==="
    );
    assert_eq!(
        found,
        Some(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID)),
        "T105: ← stays enabled after a press at index 2 (a disclosure) and must keep its own \
         focus. Found {found:?} instead."
    );
}

#[test]
fn history_previous_at_index_1_focuses_next() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("history-previous-focuses-next");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut dialog = dialog_with_three_entry_history();
    let _ = dialog.update(Message::HistoryPrevious); // index 2 -> 1
    let (messages, renderer, cache) =
        tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_PREVIOUS_ID);
    eprintln!("=== Enter on ← at index 1 -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::HistoryPrevious)),
        "pressing ← at index 1 must publish HistoryPrevious - got {messages:?}"
    );
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::HistoryPrevious))
        .expect("asserted present above");

    let found = focus_after_running_task(&mut dialog, message, renderer, cache);
    eprintln!(
        "=== focus after running ← 1 -> 0's own returned Task (← now disabled) -> {found:?} \
         (expected Some(next)) ==="
    );
    assert_eq!(
        found,
        Some(Id::from(MediaFocusDialog::HISTORY_NEXT_ID)),
        "T105 (review 206 R3, R2): ← disables itself at index 0 - a replacement; `update.rs` \
         must return a Task that focuses → explicitly instead, in the same update - and \
         actually running that real Task must land focus there. On unmodified main, \
         `update.rs` returns only the refetch Task for this transition, so no focus action is \
         returned at all. Found {found:?} instead."
    );

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn history_next_at_index_0_keeps_focus_on_next() {
    let mut dialog = dialog_with_three_entry_history();
    let _ = dialog.update(Message::HistoryPrevious); // index 2 -> 1
    let _ = dialog.update(Message::HistoryPrevious); // index 1 -> 0
    let (messages, renderer, cache) = tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_NEXT_ID);
    eprintln!("=== Enter on → at index 0 -> {messages:?} ===");
    assert!(
        messages.iter().any(|m| matches!(m, Message::HistoryNext)),
        "pressing → at index 0 must publish HistoryNext - got {messages:?}"
    );

    let found = focused_id_after_next_frame(&dialog, renderer, cache);
    eprintln!("=== focus after → 0 -> 1, nothing applied -> {found:?} (expected Some(next)) ===");
    assert_eq!(
        found,
        Some(Id::from(MediaFocusDialog::HISTORY_NEXT_ID)),
        "T105: → stays enabled after a press at index 0 (a disclosure) and must keep its own \
         focus. Found {found:?} instead."
    );
}

#[test]
fn history_next_at_index_1_focuses_previous() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("history-next-focuses-previous");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut dialog = dialog_with_three_entry_history();
    let _ = dialog.update(Message::HistoryPrevious); // index 2 -> 1
    let (messages, renderer, cache) = tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_NEXT_ID);
    eprintln!("=== Enter on → at index 1 -> {messages:?} ===");
    assert!(
        messages.iter().any(|m| matches!(m, Message::HistoryNext)),
        "pressing → at index 1 must publish HistoryNext - got {messages:?}"
    );
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::HistoryNext))
        .expect("asserted present above");

    let found = focus_after_running_task(&mut dialog, message, renderer, cache);
    eprintln!(
        "=== focus after running → 1 -> 2's own returned Task (→ now disabled) -> {found:?} \
         (expected Some(previous)) ==="
    );
    assert_eq!(
        found,
        Some(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID)),
        "T105 (review 206 R3, R2): → disables itself at index 2 - a replacement; `update.rs` \
         must return a Task that focuses ← explicitly instead, in the same update - and \
         actually running that real Task must land focus there. On unmodified main, \
         `update.rs` returns only the refetch Task for this transition, so no focus action is \
         returned at all. Found {found:?} instead."
    );

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
