use super::*;
use iced::widget::text;
use snora::{Toast, ToastIntent};

#[test]
fn setup_screen_layout_carries_startup_toasts() {
    // RFC 041: App::new() now resolves and creates real data
    // locations. Without this override it would touch this machine's
    // actual platform config/data/cache directories - isolate to a
    // scratch dir instead, restoring any ambient value afterward so
    // this test does not leak state to others in the same binary.
    //
    // Task 023: `ARAMA_DATA_HOME` is process-global - hold the shared
    // lock for the mutation window so this can never interleave with
    // `core::tests`'s own `ARAMA_DATA_HOME`-mutating tests.
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = std::env::temp_dir().join(format!(
        "arama-view-test-{}-setup-screen-toasts",
        std::process::id()
    ));
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    let existing_toasts = app.toasts.len();
    app.toasts.push(Toast::new(
        99,
        ToastIntent::Warning,
        "Startup warning",
        "visible on setup",
        Message::ToastDismiss(99),
    ));

    let layout = app.toast_layout(text("setup").into());

    assert_eq!(layout.toasts.len(), existing_toasts + 1);
    assert_eq!(layout.toast_position, ToastPosition::BottomEnd);
    assert!(layout.side_bar.is_none());
    assert!(layout.footer.is_none());
}
