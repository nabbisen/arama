use std::process::Command;
use std::time::{Duration, Instant};

use super::super::{RunError, run_bounded};
use super::limits;

#[test]
fn a_child_that_writes_more_than_the_stdout_limit_is_rejected_as_too_large() {
    let mut command = Command::new("sh");
    command.args(["-c", "yes 0123456789abcdef | head -c 4096; exit 0"]);
    let mut lim = limits(Duration::from_secs(5));
    lim.max_stdout_bytes = Some(1024);

    let started = Instant::now();
    let result = run_bounded(command, lim, None);
    let elapsed = started.elapsed();

    assert!(
        matches!(result, Err(RunError::OutputTooLarge { limit: 1024, .. })),
        "expected OutputTooLarge, got {result:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "a too-large child must be killed promptly, took {elapsed:?}"
    );
}

#[test]
fn stdout_at_exactly_the_limit_succeeds_one_byte_more_does_not() {
    let mut ok_command = Command::new("sh");
    ok_command.args(["-c", "printf '0123456789'"]); // 10 bytes
    let mut ok_limits = limits(Duration::from_secs(5));
    ok_limits.max_stdout_bytes = Some(10);
    let ok_result = run_bounded(ok_command, ok_limits, None);
    assert!(
        matches!(ok_result, Ok(ref bytes) if bytes.len() == 10),
        "exactly the limit must succeed, got {ok_result:?}"
    );

    let mut over_command = Command::new("sh");
    over_command.args(["-c", "printf '0123456789X'"]); // 11 bytes
    let mut over_limits = limits(Duration::from_secs(5));
    over_limits.max_stdout_bytes = Some(10);
    let over_result = run_bounded(over_command, over_limits, None);
    assert!(
        matches!(over_result, Err(RunError::OutputTooLarge { limit: 10, .. })),
        "one byte over the limit must be rejected, got {over_result:?}"
    );
}

#[test]
fn a_chatty_stderr_child_completes_without_deadlock_and_the_kept_tail_is_bounded() {
    let mut command = Command::new("sh");
    // Well past a typical 64 KiB pipe buffer.
    command.args(["-c", "yes 'filling the pipe' | head -c 300000 1>&2; exit 0"]);
    let mut lim = limits(Duration::from_secs(5));
    lim.max_stderr_kept_bytes = 1024;

    let started = Instant::now();
    let result = run_bounded(command, lim, None);
    let elapsed = started.elapsed();

    assert!(result.is_ok(), "expected success, got {result:?}");
    assert!(
        elapsed < Duration::from_secs(5),
        "a drained chatty child should finish promptly, took {elapsed:?}"
    );

    // Force a failing exit this time so the kept stderr tail is
    // actually surfaced, and check it is bounded.
    let mut fail_command = Command::new("sh");
    fail_command.args(["-c", "yes 'filling the pipe' | head -c 300000 1>&2; exit 1"]);
    let mut fail_limits = limits(Duration::from_secs(5));
    fail_limits.max_stderr_kept_bytes = 1024;
    let fail_result = run_bounded(fail_command, fail_limits, None);
    match fail_result {
        Err(RunError::Failed { stderr_tail }) => {
            assert!(
                stderr_tail.len() <= 1024 + 32, // UTF-8 lossy replacement slack
                "kept stderr tail must be bounded near the cap, was {} bytes",
                stderr_tail.len()
            );
        }
        other => panic!("expected Failed with a kept stderr tail, got {other:?}"),
    }
}
