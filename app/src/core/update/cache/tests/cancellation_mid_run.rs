use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Instant;

use arama_env::DATA_HOME_ENV_VAR;

use crate::core::ARAMA_DATA_HOME_TEST_LOCK;
use crate::core::update::cache::{THUMBNAIL_CHUNK_SIZE, run_thumbnail_phase_with_hook};

use super::thumbnail_phase_fixture;

/// The property RFC 047 S3.2 is actually about: setting the flag
/// mid-run must leave *some* work undone (not every chunk already
/// dispatched) and must return in time bounded by roughly one
/// chunk's processing cost, not by finishing the whole directory.
#[test]
fn run_thumbnail_phase_stops_early_once_cancel_flag_is_set() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(DATA_HOME_ENV_VAR);
    // Enough chunks that cancelling after the first one leaves real
    // work undone: too few and the whole run could finish inside
    // that first chunk, which would prove nothing either way.
    let file_count = THUMBNAIL_CHUNK_SIZE * 40;
    let (data_home, source_dir, dir_node) = thumbnail_phase_fixture("cancel-mid-run", file_count);
    unsafe {
        std::env::set_var(DATA_HOME_ENV_VAR, &data_home);
    }

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let cancel_flag = Arc::new(AtomicBool::new(false));

    // Review 162 (T061's second rework): set *inside* the hook,
    // which runs synchronously on the same thread right after a
    // chunk's results are folded in and strictly before the loop's
    // next iteration checks the flag (`run_thumbnail_phase_with_hook`
    // - no `.await` happens in between). That ordering makes the
    // result exactly one chunk's worth **by construction**, not by a
    // separate thread racing to set the flag before the next
    // `spawn_blocking` call happens to be reached - the previous
    // version of this test raced a canceller thread against that
    // window, which was real (the assertion allowed for it) but not
    // a guarantee the comment above it claimed.
    let hook_flag = cancel_flag.clone();
    let started = Instant::now();
    let results = runtime
        .block_on(run_thumbnail_phase_with_hook(
            dir_node,
            cancel_flag,
            move |_cumulative| {
                hook_flag.store(true, Ordering::Relaxed);
            },
        ))
        .expect("the isolated fixture cache opens cleanly");
    let elapsed = started.elapsed();

    eprintln!(
        "=== T061 evidence: cancelled as soon as the first chunk of \
         {THUMBNAIL_CHUNK_SIZE} finished, {} of {file_count} files processed, \
         run_thumbnail_phase returned after {elapsed:?} ===",
        results.len()
    );

    assert_eq!(
        results.len(),
        THUMBNAIL_CHUNK_SIZE,
        "the flag is set inside the hook, before the loop's next iteration can check it - \
         exactly one chunk's worth must run, not more and not fewer, by construction"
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
