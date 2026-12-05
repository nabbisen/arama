//! Review 201 R5: `CacheRequire` carries no run, so R1 is still
//! incompletely closed. `handle_cache_require` used to read the
//! current run back off `self.cache_activity`, under the comment
//! "every call site reaches this handler synchronously, right after
//! `begin_indexing`" - that is false. Every start path returns
//! `Task::done(Message::CacheRequire { .. })`, a separate, async
//! message the runtime can reorder relative to other messages.
//!
//! Two quick folder selections, handled in order but with their
//! `CacheRequire` messages handled out of order relative to the
//! selections themselves, reproduce the race:
//!
//!   1. Select A: `Indexing { A, run 1 }`; `CacheRequire` #1 is queued.
//!   2. Select B: `abort_indexing` finds no task yet (the thumbnail
//!      task for A has not started - #1 has not been handled yet
//!      either). State becomes `Indexing { B, run 2 }`; #2 is queued.
//!   3. #1 is handled. The bug read back run **2** (current) instead
//!      of the run #1 actually belongs to (1), so it started a
//!      thumbnail task for A - mislabeled as run 2.
//!   4. #2 is handled, reads run 2 again, starts a second task and
//!      overwrites `task_handle`/`cancel_flag` - the first task (A's,
//!      wrongly labelled B) is now unstoppable.
//!   5. That orphaned task's completion later carries run 2 (current
//!      at delivery time), passes the stale check, and would
//!      eventually call `finish_indexing(2)` while B is still
//!      writing - reopening the exact race R1 exists to close.
//!
//! The fix threads the run through `Message::CacheRequire` itself
//! (built by `begin_indexing`'s own return value, review 201 R5) and
//! checks it against `is_current_indexing_run` *first*, before
//! touching any state - a message for an already-replaced run starts
//! nothing at all.

use super::*;

/// Drives the two selections described above through the real
/// `App::update` path and returns the live `App` positioned exactly
/// where the race begins - `Indexing { B, run_b }`, with neither
/// `CacheRequire` yet delivered - alongside both runs and both
/// cleanup handles, the same tuple shape `deferred_indexing.rs` and
/// the R2 wait-reason tests already use.
#[allow(clippy::type_complexity)]
fn two_quick_selections(
    label: &str,
) -> (
    App,
    u64,
    u64,
    PathBuf,
    PathBuf,
    std::sync::MutexGuard<'static, ()>,
    Option<std::ffi::OsString>,
    PathBuf,
) {
    let guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home(label);
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let dir_a = std::env::temp_dir().join(format!(
        "arama-t100-r5-reordered-{}-{label}-a",
        std::process::id()
    ));
    let dir_b = std::env::temp_dir().join(format!(
        "arama-t100-r5-reordered-{}-{label}-b",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();

    let mut app = App::new().0;
    app.setup.finished = true;

    // Select A: queues CacheRequire #1 (its Task is never polled here -
    // exactly the point: nothing has delivered it yet).
    let _ = app.update(Message::HeaderMessage(
        arama_ui_layout::header::message::Message::Event(
            arama_ui_layout::header::message::Event::DirSelect(dir_a.clone()),
        ),
    ));
    let run_a = app
        .cache_activity
        .current_indexing_run()
        .expect("selecting A must start Indexing");
    assert_eq!(app.cache_activity.indexing_path(), Some(dir_a.as_path()));

    // Select B before #1 is ever handled: the single-task rule
    // replaces A's run with B's, queuing CacheRequire #2. `abort_indexing`
    // finds no task yet (A's own CacheRequire was never delivered, so
    // no thumbnail task has started), exactly as the review describes.
    let _ = app.update(Message::HeaderMessage(
        arama_ui_layout::header::message::Message::Event(
            arama_ui_layout::header::message::Event::DirSelect(dir_b.clone()),
        ),
    ));
    let run_b = app
        .cache_activity
        .current_indexing_run()
        .expect("selecting B must start Indexing");
    assert_eq!(app.cache_activity.indexing_path(), Some(dir_b.as_path()));
    assert_ne!(
        run_a, run_b,
        "B must have been assigned a fresh run, not A's"
    );
    assert!(
        app.task_handle.is_none(),
        "neither CacheRequire has been delivered yet - no task has started"
    );

    (app, run_a, run_b, dir_a, dir_b, guard, previous, scratch)
}

fn cleanup(
    scratch: &PathBuf,
    dir_a: &PathBuf,
    dir_b: &PathBuf,
    previous: Option<std::ffi::OsString>,
) {
    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(scratch);
    let _ = std::fs::remove_dir_all(dir_a);
    let _ = std::fs::remove_dir_all(dir_b);
}

/// The review's own race, exactly as described: deliver #1 (A's
/// `CacheRequire`) after B has already replaced A - nothing may
/// start, and the state must still read `Indexing { B, run_b }`. Then
/// deliver #2 (B's `CacheRequire`) - it must start for real.
#[test]
fn a_cache_require_for_a_replaced_run_starts_nothing_and_the_next_one_still_does() {
    let (mut app, run_a, run_b, dir_a, dir_b, _guard, previous, scratch) =
        two_quick_selections("a-replaced-run-starts-nothing");

    // #1, for A, delivered first (it was queued first) but after B has
    // already taken over. Before the fix, this read back the CURRENT
    // run (B's) instead of checking the run it actually carries (A's),
    // and started a thumbnail task for A mislabeled as B's run.
    let _ = app.update(Message::CacheRequire {
        target: None,
        run: run_a,
    });

    assert!(
        app.task_handle.is_none(),
        "a CacheRequire for an already-replaced run must start no task at all - \
         before the fix, this started a thumbnail task for A, mislabeled as B's run"
    );
    assert_eq!(
        app.cache_activity.indexing_path(),
        Some(dir_b.as_path()),
        "B's state must be completely untouched by A's stale CacheRequire"
    );
    assert_eq!(
        app.cache_activity.current_indexing_run(),
        Some(run_b),
        "the run must still be B's, not changed by A's stale message"
    );

    // #2, for B, delivered next - this one must actually start.
    let _ = app.update(Message::CacheRequire {
        target: None,
        run: run_b,
    });

    assert!(
        app.task_handle.is_some(),
        "B's own CacheRequire must start a real task - it is the current run"
    );

    cleanup(&scratch, &dir_a, &dir_b, previous);
}

/// A `CacheRequire` that arrives after Stop starts nothing: Stop ends
/// `Indexing` (`finish_indexing`), so by the time a now-stale
/// `CacheRequire` for the stopped run is delivered,
/// `is_current_indexing_run` is already false for it.
#[test]
fn a_cache_require_arriving_after_stop_starts_nothing() {
    let (mut app, run_a, _run_b, dir_a, dir_b, _guard, previous, scratch) =
        two_quick_selections("after-stop-starts-nothing");

    // Stop ends whichever run is current (B's) - same as the Cache
    // page's own Stop button, `StopRequest`.
    let _ = app.update(Message::CachePageMessage(
        arama_ui_main::views::cache_page::message::Message::Event(
            arama_ui_main::views::cache_page::message::Event::StopRequest,
        ),
    ));
    assert_eq!(app.cache_activity, CacheActivity::Idle);

    // A's own long-queued CacheRequire, for a run that is not merely
    // replaced but has already ended entirely.
    let _ = app.update(Message::CacheRequire {
        target: None,
        run: run_a,
    });

    assert!(
        app.task_handle.is_none(),
        "a CacheRequire for a run that has already ended (via Stop) must start nothing"
    );
    assert_eq!(
        app.cache_activity,
        CacheActivity::Idle,
        "the Idle state Stop left behind must not be disturbed by a stale CacheRequire"
    );

    cleanup(&scratch, &dir_a, &dir_b, previous);
}

/// A `CacheRequire` that arrives after the run it belongs to has
/// already *finished* (not merely been replaced) starts nothing
/// either - the ordinary end of a run reaches `Idle` the same way
/// Stop does, and a stray `CacheRequire` for that same, now-finished
/// run must find it no longer current.
#[test]
fn a_cache_require_arriving_after_its_run_already_finished_starts_nothing() {
    let guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("r5-cache-require-after-run-finished");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    let run = 7;
    // Simulate: the run started, its indexing (an empty directory, no
    // `dir_node`) completed in full and returned to Idle - the same
    // ending `handle_cache_require`'s own "nothing to index" branch
    // reaches when `target` and `self.dir_node` are both `None`.
    app.cache_activity = CacheActivity::Indexing {
        path: PathBuf::from("/does-not-matter-for-this-test"),
        run,
    };
    app.cache_activity.finish_indexing(run).unwrap();
    assert_eq!(app.cache_activity, CacheActivity::Idle);

    let _ = app.update(Message::CacheRequire { target: None, run });

    assert!(
        app.task_handle.is_none(),
        "a CacheRequire for a run that already finished must start nothing"
    );
    assert_eq!(
        app.cache_activity,
        CacheActivity::Idle,
        "Idle must not be disturbed by a stale CacheRequire for a finished run"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    drop(guard);
}
