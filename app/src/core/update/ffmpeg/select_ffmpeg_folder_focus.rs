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

use arama_ui_widgets::dialog::settings_dialog::{self, AiSettings};
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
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
