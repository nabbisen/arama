use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use super::super::{RunError, run_bounded};
use super::limits;

#[test]
fn a_process_that_never_exits_is_killed_within_the_timeout() {
    let mut command = Command::new("sh");
    command.args(["-c", "sleep 30"]);

    let started = Instant::now();
    let result = run_bounded(command, limits(Duration::from_millis(300)), None);
    let elapsed = started.elapsed();

    assert!(
        matches!(result, Err(RunError::TimedOut { .. })),
        "expected TimedOut, got {result:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "killing a hung process took {elapsed:?}"
    );
}

#[test]
fn a_process_that_exits_zero_well_within_the_timeout_succeeds() {
    let command = Command::new("true");
    let result = run_bounded(command, limits(Duration::from_secs(5)), None);
    assert!(result.is_ok(), "expected success, got {result:?}");
}

#[test]
fn a_process_that_exits_nonzero_fails_without_a_timeout_error() {
    let command = Command::new("false");
    let result = run_bounded(command, limits(Duration::from_secs(5)), None);
    assert!(
        matches!(result, Err(RunError::Failed { .. })),
        "expected Failed, got {result:?}"
    );
}

#[test]
fn a_flag_already_set_before_the_call_spawns_nothing_at_all() {
    let marker = std::env::temp_dir().join(format!(
        "arama-t088-runner-already-cancelled-marker-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&marker);

    let mut command = Command::new("sh");
    command.args(["-c", &format!("touch {marker:?}")]);

    let cancel = AtomicBool::new(true); // already set before the call starts
    let result = run_bounded(command, limits(Duration::from_secs(5)), Some(&cancel));

    assert!(
        matches!(result, Err(RunError::Cancelled)),
        "expected Cancelled, got {result:?}"
    );
    assert!(
        !marker.exists(),
        "the command ran (it left its marker) even though the flag was already set \
         before the call - it must never be spawned at all"
    );
    let _ = std::fs::remove_file(&marker);
}
