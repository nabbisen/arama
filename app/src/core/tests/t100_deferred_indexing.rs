//! T100 (handoff §6.3/§7): the one deferred-indexing slot - both
//! endings (`CacheDeleteFinished(Ok)`/`(Err)`), through the real
//! `App::update` path. A descendant of `core::tests` (`use super::*`),
//! so `app.cache_activity`/`app.pending_indexing` are readable/settable
//! directly, the same privilege every sibling test file here already
//! uses.

use super::*;

/// Common setup: an isolated `App`, with `cache_activity` forced to
/// `Deleting` (as if Confirm had just started a real delete) and a
/// fresh target directory to select in the Explorer while it runs.
fn deleting_app(label: &str) -> (App, PathBuf, PathBuf, std::sync::MutexGuard<'static, ()>) {
    let guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let scratch = scratch_data_home(label);
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let new_dir = std::env::temp_dir().join(format!(
        "arama-t100-deferred-{}-{label}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&new_dir);
    std::fs::create_dir_all(&new_dir).unwrap();

    let mut app = App::new().0;
    app.cache_activity = CacheActivity::Deleting;

    (app, scratch, new_dir, guard)
}

fn cleanup(scratch: &PathBuf, new_dir: &PathBuf, previous: Option<std::ffi::OsString>) {
    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(scratch);
    let _ = std::fs::remove_dir_all(new_dir);
}

/// §7: "select a folder during `Deleting`; the run has not started;
/// send `CacheDeleteFinished(Ok)`; the run starts, for the latest
/// folder selected."
#[test]
fn deferred_indexing_starts_on_a_successful_delete_for_the_latest_folder() {
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let (mut app, scratch, new_dir, _guard) = deleting_app("ok-ending-starts-for-latest-folder");

    // Explorer navigation is never refused - the folder is shown at
    // once, but `cache_activity` must stay `Deleting`, not move to
    // `Indexing`, while the delete is still in progress.
    let _ = app.update(Message::HeaderMessage(
        arama_ui_layout::header::message::Message::Event(
            arama_ui_layout::header::message::Event::DirSelect(new_dir.clone()),
        ),
    ));
    assert_eq!(
        app.settings.root_dir_path,
        new_dir.to_string_lossy(),
        "the folder must be adopted at once, regardless of the deferral \
         (handoff §6.2/§10: Explorer selection is never refused)"
    );
    assert_eq!(
        app.cache_activity,
        CacheActivity::Deleting,
        "the run must not have started while the delete is still in progress"
    );
    assert!(
        app.pending_indexing.is_some(),
        "the folder choice must be recorded as a deferred request"
    );

    // The delete finishes successfully.
    let _ = app.update(Message::CacheDeleteFinished(Ok(())));

    assert_eq!(
        app.cache_activity,
        CacheActivity::Indexing {
            path: new_dir.clone()
        },
        "the deferred run must start for the latest folder selected, once Idle"
    );
    assert!(
        app.pending_indexing.is_none(),
        "the deferred slot must be cleared once its request has started"
    );

    cleanup(&scratch, &new_dir, previous);
}

/// §7's other ending: the same deferral, but the delete fails.
#[test]
fn deferred_indexing_starts_on_a_failed_delete_for_the_latest_folder() {
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let (mut app, scratch, new_dir, _guard) = deleting_app("err-ending-starts-for-latest-folder");

    let _ = app.update(Message::HeaderMessage(
        arama_ui_layout::header::message::Message::Event(
            arama_ui_layout::header::message::Event::DirSelect(new_dir.clone()),
        ),
    ));
    assert_eq!(app.cache_activity, CacheActivity::Deleting);
    assert!(app.pending_indexing.is_some());

    // The delete fails - a failed delete also returns to `Idle` (§6.3).
    let _ = app.update(Message::CacheDeleteFinished(Err("disk full".to_owned())));

    assert_eq!(
        app.cache_activity,
        CacheActivity::Indexing {
            path: new_dir.clone()
        },
        "a failed delete must also return to Idle and start the deferred run"
    );
    assert!(app.pending_indexing.is_none());

    cleanup(&scratch, &new_dir, previous);
}

/// "Latest wins": selecting a second folder before the delete finishes
/// must replace the first deferred request, not queue both (§10: never
/// a queue of more than one).
#[test]
fn a_second_folder_selection_while_deleting_replaces_the_first_deferred_request() {
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let (mut app, scratch, first_dir, _guard) = deleting_app("latest-wins-first-folder");

    let second_dir = std::env::temp_dir().join(format!(
        "arama-t100-deferred-{}-latest-wins-second-folder",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&second_dir);
    std::fs::create_dir_all(&second_dir).unwrap();

    let _ = app.update(Message::HeaderMessage(
        arama_ui_layout::header::message::Message::Event(
            arama_ui_layout::header::message::Event::DirSelect(first_dir.clone()),
        ),
    ));
    let _ = app.update(Message::HeaderMessage(
        arama_ui_layout::header::message::Message::Event(
            arama_ui_layout::header::message::Event::DirSelect(second_dir.clone()),
        ),
    ));
    assert_eq!(
        app.cache_activity,
        CacheActivity::Deleting,
        "still deleting - neither selection may have started a run"
    );

    let _ = app.update(Message::CacheDeleteFinished(Ok(())));

    assert_eq!(
        app.cache_activity,
        CacheActivity::Indexing {
            path: second_dir.clone()
        },
        "the second (latest) folder must be the one that starts, not the first"
    );

    cleanup(&scratch, &first_dir, previous.clone());
    let _ = std::fs::remove_dir_all(&second_dir);
}
