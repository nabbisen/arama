use std::sync::{Arc, atomic::AtomicBool};

use arama_env::DATA_HOME_ENV_VAR;

use crate::core::ARAMA_DATA_HOME_TEST_LOCK;
use crate::core::update::cache::{THUMBNAIL_CHUNK_SIZE, run_thumbnail_phase};

use super::thumbnail_phase_fixture;

#[test]
fn run_thumbnail_phase_processes_every_file_when_never_cancelled() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(DATA_HOME_ENV_VAR);
    let file_count = THUMBNAIL_CHUNK_SIZE * 3 + 7; // spans several chunks, not a round number of them
    let (data_home, source_dir, dir_node) = thumbnail_phase_fixture("full-run", file_count);
    unsafe {
        std::env::set_var(DATA_HOME_ENV_VAR, &data_home);
    }

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let results = runtime
        .block_on(run_thumbnail_phase(dir_node, cancel_flag))
        .expect("the isolated fixture cache opens cleanly");

    assert_eq!(
        results.len(),
        file_count,
        "an uncancelled run must process every file"
    );
    let failures: Vec<_> = results.iter().filter(|(_, r)| r.is_err()).collect();
    assert!(
        failures.is_empty(),
        // Review 161: described precisely, not as a decode check -
        // `ImageCacheWriter::onetime` configures no `thumbnail_dir`,
        // so `ensure_thumbnail` returns early and this phase never
        // calls `image::open` at all (confirmed by reading both).
        // This only proves the freshness-tracking row write itself
        // succeeds for every file.
        "every file's freshness-tracking row must write successfully: {failures:?}"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&data_home);
    let _ = std::fs::remove_dir_all(&source_dir);
}

/// Cancelling *before* the first chunk ever dispatches must return
/// an empty result, not panic or hang - the same shape
/// `handle_cache_require`'s `!ret.is_empty()` check downstream
/// depends on to correctly skip the embedding phase.
#[test]
fn run_thumbnail_phase_returns_empty_when_already_cancelled_before_starting() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(DATA_HOME_ENV_VAR);
    let (data_home, source_dir, dir_node) =
        thumbnail_phase_fixture("pre-cancelled", THUMBNAIL_CHUNK_SIZE * 2);
    unsafe {
        std::env::set_var(DATA_HOME_ENV_VAR, &data_home);
    }

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let cancel_flag = Arc::new(AtomicBool::new(true));
    let results = runtime
        .block_on(run_thumbnail_phase(dir_node, cancel_flag))
        .expect("the isolated fixture cache opens cleanly");

    assert!(
        results.is_empty(),
        "a flag already set before the first chunk must produce no results"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&data_home);
    let _ = std::fs::remove_dir_all(&source_dir);
}
