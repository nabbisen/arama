//! Review 201 R1: the architect's own error in the T100 handoff (§6.1
//! said "any of them -> `Idle`") left `CacheActivity::finish()`
//! ending whichever run happened to be current, not necessarily the
//! run a completion actually belonged to. RFC 047's single-task rule
//! lets a newer run (a different folder chosen, or a Settings change)
//! replace an older one still in flight - its thumbnail/embedding
//! phase keeps running on its own `spawn_blocking` thread regardless,
//! and its completion message is still queued. Before this fix, that
//! stale completion would call `finish()`, setting `Idle` while the
//! *replacement* run was still writing to the cache - silently
//! re-enabling Cache delete/Prune mid-run, the exact case T100 exists
//! to prevent, just shifted to this narrower race.
//!
//! The fix threads a run identity (`App::begin_indexing`'s own
//! monotonic counter) through both completion messages, and replaces
//! `finish()` with typed endings that check it
//! (`CacheActivity::finish_indexing`, see
//! `app/src/core/tests/cache_activity.rs` for its own unit-level
//! coverage). These two tests exercise the guarantee through the real
//! `App::update` path, simulating exactly the race above: run A
//! started, replaced by run B, then A's stale completion arrives.

use super::*;

/// §7 (review 201 R1): "start run A, replace with run B, deliver
/// `EmbeddingCacheFinished` for A - assert state stays `Indexing{B}`
/// and Cache-delete/Prune stay disabled."
///
/// Also proves the stale completion is dropped *before* any of the
/// ordinary completion handling runs: `embedding_completed` stays
/// `false` (the real handler sets it `true`), and `task_handle`/
/// `cancel_flag` are left exactly as they were, not cleared.
#[test]
fn stale_embedding_cache_finished_for_a_replaced_run_is_dropped() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("stale-embedding-cache-finished");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    let run_a = 10;
    let run_b = 11;
    let path_b = PathBuf::from(&app.settings.root_dir_path).join("replacement-run");

    // Run A started, then was replaced by run B (the single-task
    // rule) - exactly what `begin_indexing` does in production, done
    // directly here since the race is "A's own completion queued
    // before the replacement, delivered after."
    app.cache_activity = CacheActivity::Indexing {
        path: path_b.clone(),
        run: run_b,
    };
    app.embedding_completed = false;
    app.task_handle = None;
    app.cancel_flag = None;

    let _ = app.update(Message::EmbeddingCacheFinished(
        Ok(arama_ai::pipeline::encode::image::embeddings::EmbeddingRunReport::default()),
        run_a,
    ));

    assert_eq!(
        app.cache_activity,
        CacheActivity::Indexing {
            path: path_b,
            run: run_b
        },
        "a stale completion for run A must not touch run B's state at all"
    );
    assert!(
        !app.embedding_completed,
        "the real (non-stale) handler sets this true - a dropped stale completion must not"
    );
    assert!(
        app.task_handle.is_none() && app.cancel_flag.is_none(),
        "a dropped stale completion must not touch task_handle/cancel_flag either"
    );

    // The user-visible guarantee T100 exists for: Cache delete/Prune
    // stay disabled, because the state the buttons actually read
    // still says `Indexing`.
    assert_eq!(
        app.cache_activity_blocker(),
        Some(arama_ui_widgets::dialog::settings_dialog::CacheActivityBlocker::Indexing),
        "Cache delete must still read as blocked by Indexing, not silently re-enabled"
    );
    assert!(
        !app.cache_page
            .prune_enabled(matches!(app.cache_activity, CacheActivity::Idle)),
        "Prune must still be disabled - cache_activity never became Idle"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// §7 (review 201 R1): "the same setup, deliver a stale
/// `ThumbnailCacheFinished` for A - assert it starts no embedding
/// phase and leaves `task_handle` unchanged."
///
/// Uses an `Err` result so the ordinary (non-stale) path's own
/// distinctive side effect - pushing `toast.indexing_unavailable` -
/// makes "no processing happened at all" directly provable: a dropped
/// stale completion must push no toast, must not touch `task_handle`,
/// and - the embedding-phase claim itself - must never reach the
/// `Task::perform(image_embedding(...), ...)` dispatch that would
/// start one.
#[test]
fn stale_thumbnail_cache_finished_for_a_replaced_run_is_dropped() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("stale-thumbnail-cache-finished");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    let run_a = 20;
    let run_b = 21;
    let path_b = PathBuf::from(&app.settings.root_dir_path).join("replacement-run");

    app.cache_activity = CacheActivity::Indexing {
        path: path_b.clone(),
        run: run_b,
    };
    app.task_handle = None;
    let toasts_before = app.toasts.len();

    let _ = app.update(Message::ThumbnailCacheFinished(
        Err("run A's cache could not be opened".to_owned()),
        run_a,
    ));

    assert_eq!(
        app.cache_activity,
        CacheActivity::Indexing {
            path: path_b,
            run: run_b
        },
        "a stale completion for run A must not touch run B's state at all"
    );
    assert!(
        app.task_handle.is_none(),
        "a dropped stale completion must leave task_handle exactly as it was - \
         started no embedding phase, which is the only thing that would set it"
    );
    assert_eq!(
        app.toasts.len(),
        toasts_before,
        "a dropped stale completion must push no toast at all - the ordinary \
         path's own Err handling (toast.indexing_unavailable) must never run \
         for a completion that is not the current run's"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
