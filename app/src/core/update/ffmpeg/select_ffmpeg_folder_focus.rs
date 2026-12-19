//! T105 rework (review 206 R3): Settings -> AI's *Select ffmpeg
//! folder* disables itself the instant it is pressed
//! (`pick_ffmpeg_directory`, same file as this module's parent) -
//! before the native picker it opens even returns. The architect
//! decided the successor: back on itself, once the `update` that
//! re-enables it (`handle_ffmpeg_directory_picked`) runs with the
//! picker's own result.
//!
//! Per the handoff's own established precedent (other controls that
//! open external pickers are reached-only, never operated, in this
//! project's testing) and review 206 R3's own instruction, this is
//! headless-only - no real-window capture, since that would mean
//! opening a real native file picker on the shared desktop.
//!
//! Technique: a real `App`, with Settings navigated to the Ai tab so
//! the button actually renders as a focus target
//! (`focus_continuity_after_activation.rs`'s own pattern for reaching
//! that tab). Rather than simulating the Select button's own keyboard
//! press (which would start a real `rfd::AsyncFileDialog` `Task` this
//! test must never run), `self.ffmpeg_authority.begin_picker()` is
//! called directly - `pub(super)` in `state.rs`, reachable from here
//! because this module is a descendant of `ffmpeg` - to get the exact
//! same epoch `pick_ffmpeg_directory` itself would have produced,
//! without running its `Task` at all. `Message::FfmpegDirectoryPicked`
//! with `directory: None` is the *Cancelled* arm (`plan_selection_
//! pick`'s own test, `picker_cancel_is_silent_but_relative_preflight_
//! is_actionable`, confirms `None` maps to `Cancelled`) - the simplest
//! real path through `handle_ffmpeg_directory_picked`, needing no
//! further cache/filesystem isolation beyond the usual `ARAMA_DATA_
//! HOME` scratch every `App::new()`-based test already needs.
//!
//! Review 206 R2: `crate::core::test_support::run_focus_task` (shared
//! by every such test in this crate) actually runs the `Task`
//! `update()` returns (collecting its `Action::Widget` operations
//! against the real `UserInterface`), rather than hand-applying a
//! stand-in focus operation - so this fails on `main` because `handle_
//! ffmpeg_directory_picked`'s `Cancelled`/`Rejected` arms return
//! `Task::none()` there, not because an id is unreachable.
//!
//! **Review 206 round 4 (R11), added below.** The *Accepted* path
//! (`SelectionPickPlan::Request`) stays disabled for its own async
//! candidate check and is re-enabled later, in a separate `update`
//! call, by one of four sites in `handle_ffmpeg_discovery_event`/
//! `handle_ffmpeg_stream_closed` - all four now call `App::reenable_
//! select_ffmpeg_folder` (private to `ffmpeg.rs` and its own
//! descendant modules, reachable from here the same way `begin_
//! picker`/`begin` already are). Rather than driving the real ffmpeg
//! discovery state machine through all four sites (heavy, and the
//! `Retained`/`PublishedReady` sites need a `ValidatedSelection` this
//! crate cannot construct without a real, validated ffmpeg pair - see
//! `similar_videos`'s own equivalent gap, `media_focus_dialog/
//! similar_media/tests.rs`), these two tests call `reenable_select_
//! ffmpeg_folder` directly - it is the one function every site calls,
//! so this proves the fix's own behaviour without needing a second,
//! heavier harness for each of the four call sites individually. The
//! four call sites themselves are verified by reading the diff: each
//! now calls this same function in place of a bare `set_ffmpeg_select_
//! enabled(true)`.

use arama_ui_widgets::dialog::settings_dialog::{self, AiSettings};
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, focusable};
use iced_test::runtime::UserInterface;

use crate::core::test_support::{focused_id, redraw, run_focus_task};
use crate::core::{ARAMA_DATA_HOME_TEST_LOCK, App, NavPage, message::Message};

#[test]
fn ffmpeg_directory_picker_cancelled_refocuses_select_button() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch =
        std::env::temp_dir().join(format!("arama-t105-ffmpeg-picker-{}", std::process::id()));
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Settings;
    let _ = app
        .settings_page
        .update(settings_dialog::message::Message::TabSelect(
            settings_dialog::Tab::Ai,
        ));

    // The exact epoch `pick_ffmpeg_directory` itself would have
    // produced, without running its own (real native-dialog) `Task`.
    let picker_epoch = app
        .ffmpeg_authority
        .begin_picker()
        .expect("a fresh App has no picker already in flight");

    let mut renderer =
        iced_test::futures::futures::executor::block_on(iced_test::renderer::Renderer::new(
            iced_test::core::Font::DEFAULT,
            iced::Pixels(16.0),
            std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
        ))
        .expect("create a new headless renderer");

    // Unlike every other R3 test, nothing is pressed here at all (the
    // picker is reached directly, never operated - see the module doc
    // comment above), so there is no need to build a widget tree
    // before this one real `update()` call, only after it, to probe
    // the frame that call's own `Task` actually focuses.
    let task = app.update(Message::FfmpegDirectoryPicked {
        picker_epoch,
        directory: None,
    });
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        iced_test::runtime::user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);
    let _ = run_focus_task(task, &mut renderer, &mut raw);

    let found = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus after running the picker-cancelled Task -> {found:?} (expected \
         Some({:?})) ===",
        AiSettings::SELECT_FFMPEG_FOLDER_ID
    );
    assert_eq!(
        found,
        Some(Id::from(AiSettings::SELECT_FFMPEG_FOLDER_ID)),
        "T105 (review 206 R3, R2): the picker returned (cancelled); nothing disables *Select \
         ffmpeg folder* again in this arm, so its successor, decided by the architect, is \
         itself - `handle_ffmpeg_directory_picked`'s Cancelled arm must return a Task that \
         focuses it again, and actually running that real Task must land focus there. On \
         unmodified main this arm returns Task::none(), so nothing is focused. Found \
         {found:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Builds a real `App` with Settings navigated to the Ai tab, like the
/// Cancelled-path test above - the review's own instruction is that
/// this already-working harness is sufficient for the Accepted path
/// too, no new one needed.
fn settings_app_on_ai_tab(data_home: &std::path::Path) -> App {
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, data_home);
    }
    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Settings;
    let _ = app
        .settings_page
        .update(settings_dialog::message::Message::TabSelect(
            settings_dialog::Tab::Ai,
        ));
    app
}

#[test]
fn reenable_select_ffmpeg_folder_focuses_it_when_nothing_else_is_focused() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = std::env::temp_dir().join(format!(
        "arama-t105-ffmpeg-reenable-nothing-focused-{}",
        std::process::id()
    ));
    let mut app = settings_app_on_ai_tab(&scratch);
    // T105 rework (review 206 round 4/R11): mirror the real pre-
    // condition (disabled for the async candidate check) right before
    // the fix re-enables it, in the same order the four real call
    // sites do - `App::reenable_select_ffmpeg_folder` needs `&mut
    // app`, so (like the Cancelled-path test above) it must run before
    // `app.view()` is ever called, not after.
    app.settings_page.set_ffmpeg_select_enabled(false);
    let task = app.reenable_select_ffmpeg_folder();

    let mut renderer =
        iced_test::futures::futures::executor::block_on(iced_test::renderer::Renderer::new(
            iced_test::core::Font::DEFAULT,
            iced::Pixels(16.0),
            std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
        ))
        .expect("create a new headless renderer");
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        iced_test::runtime::user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);
    // Nothing focused beforehand, regardless of whatever the dialog's
    // own default open-time focus might otherwise be - this is the
    // frame the task's own operations are about to run against.
    let mut unfocus_op = focusable::unfocus::<Message>();
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut unfocus_op),
    );
    redraw(&mut renderer, &mut raw);
    let before = focused_id(&renderer, &mut raw);
    eprintln!("=== focus before reenable_select_ffmpeg_folder -> {before:?} (expected None) ===");
    assert_eq!(before, None, "test setup: nothing must be focused yet");

    let _ = run_focus_task(task, &mut renderer, &mut raw);

    let found = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus after reenable_select_ffmpeg_folder, nothing else held it -> {found:?} \
         (expected Some({:?})) ===",
        AiSettings::SELECT_FFMPEG_FOLDER_ID
    );
    assert_eq!(
        found,
        Some(Id::from(AiSettings::SELECT_FFMPEG_FOLDER_ID)),
        "T105 (review 206 round 4, R11): the Accepted path's re-enable must focus *Select \
         ffmpeg folder* again once nothing else holds focus - on 31d0a16 the four re-enable \
         sites call only `set_ffmpeg_select_enabled(true)`, with no focus Task at all, so \
         nothing would be focused. Found {found:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn reenable_select_ffmpeg_folder_leaves_a_moved_focus_alone() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = std::env::temp_dir().join(format!(
        "arama-t105-ffmpeg-reenable-moved-on-{}",
        std::process::id()
    ));
    let mut app = settings_app_on_ai_tab(&scratch);
    // Same ordering note as the previous test: this must run before
    // `app.view()` is ever called.
    app.settings_page.set_ffmpeg_select_enabled(false);
    let task = app.reenable_select_ffmpeg_folder();

    let mut renderer =
        iced_test::futures::futures::executor::block_on(iced_test::renderer::Renderer::new(
            iced_test::core::Font::DEFAULT,
            iced::Pixels(16.0),
            std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
        ))
        .expect("create a new headless renderer");
    let element = app.view();
    let mut raw = UserInterface::build(
        element,
        iced::Size::new(1280.0, 720.0),
        iced_test::runtime::user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);
    // Stand in for "the user moved on while the candidate check ran":
    // focus the General tab's own button directly - always rendered,
    // regardless of which tab is active (`settings_dialog/view.rs`
    // builds every tab's menu button every frame).
    let mut focus_op =
        focusable::focus::<Message>(Id::from(settings_dialog::Tab::GENERAL_TAB_BUTTON_ID));
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut focus_op),
    );
    redraw(&mut renderer, &mut raw);
    let before = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus before reenable_select_ffmpeg_folder -> {before:?} (expected \
         Some(general-tab-button)) ==="
    );
    assert_eq!(
        before,
        Some(Id::from(settings_dialog::Tab::GENERAL_TAB_BUTTON_ID)),
        "test setup: the General tab button must hold focus before the reenable runs"
    );

    let _ = run_focus_task(task, &mut renderer, &mut raw);

    let found = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus after reenable_select_ffmpeg_folder, the user had moved to the General tab \
         button -> {found:?} (expected it to stay there, Select ffmpeg folder unfocused) ==="
    );
    assert_eq!(
        found,
        Some(Id::from(settings_dialog::Tab::GENERAL_TAB_BUTTON_ID)),
        "T105 (review 206 round 4, R11): a user who has moved focus elsewhere while the \
         candidate check ran must keep it there - `focus_if_unclaimed` must not focus *Select \
         ffmpeg folder* when something else already holds focus. Found {found:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
