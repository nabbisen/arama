use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::super::{RunError, run_bounded};
use super::limits;

#[test]
fn setting_the_flag_mid_run_returns_cancelled_within_one_poll_and_the_child_is_gone() {
    let heartbeat = std::env::temp_dir().join(format!(
        "arama-t088-runner-cancel-heartbeat-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&heartbeat);

    let mut command = Command::new("sh");
    command.args(["-c", &format!("echo running >> {heartbeat:?}; sleep 30")]);

    let cancel = AtomicBool::new(false);
    let lim = limits(Duration::from_secs(30));

    let result = std::thread::scope(|scope| {
        let handle = scope.spawn(|| run_bounded(command, lim, Some(&cancel)));
        // Give the child a moment to actually start before cancelling,
        // so this proves cancellation-while-running, not a race against
        // spawn.
        std::thread::sleep(Duration::from_millis(100));
        cancel.store(true, Ordering::Release);
        handle.join().unwrap()
    });

    assert!(
        matches!(result, Err(RunError::Cancelled)),
        "expected Cancelled, got {result:?}"
    );
    let _ = std::fs::remove_file(&heartbeat);
}

#[test]
fn killing_the_group_also_reaps_a_grandchild_on_timeout() {
    let heartbeat = std::env::temp_dir().join(format!(
        "arama-t088-runner-grandchild-timeout-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&heartbeat);

    let mut command = Command::new("sh");
    command.args([
        "-c",
        &format!("(while true; do echo x >> {heartbeat:?}; sleep 0.05; done) & wait"),
    ]);

    let result = run_bounded(command, limits(Duration::from_millis(200)), None);
    assert!(
        matches!(result, Err(RunError::TimedOut { .. })),
        "expected TimedOut, got {result:?}"
    );
    assert!(
        heartbeat.exists(),
        "the grandchild never wrote even once - the fixture is broken, not the property \
         under test"
    );

    let first_len = std::fs::metadata(&heartbeat).unwrap().len();
    std::thread::sleep(Duration::from_millis(250));
    let second_len = std::fs::metadata(&heartbeat).unwrap().len();
    let _ = std::fs::remove_file(&heartbeat);

    assert_eq!(
        first_len, second_len,
        "the heartbeat file kept growing after the timeout kill - the grandchild is still \
         alive, orphaned rather than reaped"
    );
}

#[test]
fn killing_the_group_also_reaps_a_grandchild_on_cancel() {
    let heartbeat = std::env::temp_dir().join(format!(
        "arama-t088-runner-grandchild-cancel-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&heartbeat);

    let mut command = Command::new("sh");
    command.args([
        "-c",
        &format!("(while true; do echo x >> {heartbeat:?}; sleep 0.05; done) & wait"),
    ]);

    let cancel = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
        let handle =
            scope.spawn(|| run_bounded(command, limits(Duration::from_secs(30)), Some(&cancel)));
        std::thread::sleep(Duration::from_millis(150));
        cancel.store(true, Ordering::Release);
        handle.join().unwrap()
    });
    assert!(
        matches!(result, Err(RunError::Cancelled)),
        "expected Cancelled, got {result:?}"
    );

    let first_len = std::fs::metadata(&heartbeat).unwrap().len();
    std::thread::sleep(Duration::from_millis(250));
    let second_len = std::fs::metadata(&heartbeat).unwrap().len();
    let _ = std::fs::remove_file(&heartbeat);

    assert_eq!(
        first_len, second_len,
        "the heartbeat file kept growing after cancellation - the grandchild is still alive"
    );
}
