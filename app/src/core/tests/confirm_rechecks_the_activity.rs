//! T100 (handoff §6.4/§7): the Confirm-for-delete race - indexing (or
//! pruning) starts for real in the gap between the Confirm dialog
//! opening and the user actually clicking Confirm, so the button-level
//! guard (disabled the moment the dialog opened) has already gone
//! stale by the time the click arrives. `handle_confirm_dialog_message`
//! re-checks `cache_activity` at confirm time for exactly this reason
//! (handoff §10: "no button-only guarding").

use super::*;

/// Simulates the race directly: force `cache_activity` to `Indexing`
/// (as if a Settings-triggered run started while Confirm was open),
/// then send the real `Confirm` message - the same message the dialog
/// sends no matter how it got onto the screen.
#[test]
fn confirm_after_indexing_starts_mid_dialog_refuses_the_delete_and_leaves_indexing_running() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("confirm-recheck-race");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    let racing_path = PathBuf::from(&app.settings.root_dir_path);
    // The race: by the time the click lands, something else has already
    // started.
    app.cache_activity = CacheActivity::Indexing {
        path: racing_path.clone(),
        run: 1,
    };
    let toasts_before = app.toasts.len();

    let _ = app.update(Message::ConfirmDialogMessage(
        arama_ui_widgets::dialog::confirm_dialog::message::Message::Confirm,
    ));

    assert_eq!(
        app.cache_activity,
        CacheActivity::Indexing {
            path: racing_path,
            run: 1
        },
        "the re-check must refuse the delete and leave the real run exactly as it was"
    );

    let new_toasts = &app.toasts[toasts_before..];
    assert!(
        new_toasts
            .iter()
            .any(|toast| toast.title == "Cache not deleted"
                && toast.message == "The cache was not deleted: indexing started first."),
        "a refusal toast naming what actually blocked it must appear: {:?}",
        new_toasts
            .iter()
            .map(|toast| (&toast.title, &toast.message))
            .collect::<Vec<_>>()
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// The mirror case: nothing is racing (`Idle`), so Confirm really does
/// start a delete - `cache_activity` must become `Deleting`. Without
/// this, the test above could pass merely because `begin_deleting`
/// trivially never succeeds.
#[test]
fn confirm_while_idle_really_does_start_a_delete() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("confirm-recheck-idle-control");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.cache_activity = CacheActivity::Idle;

    let _ = app.update(Message::ConfirmDialogMessage(
        arama_ui_widgets::dialog::confirm_dialog::message::Message::Confirm,
    ));

    assert_eq!(
        app.cache_activity,
        CacheActivity::Deleting,
        "with nothing racing, Confirm must really start the delete"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
