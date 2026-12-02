use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use super::super::{RunError, run_bounded};
use super::limits;

#[test]
fn a_flag_already_set_before_the_call_spawns_nothing_at_all() {
    let marker = std::env::temp_dir().join(format!(
        "arama-t088-runner-already-cancelled-marker-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&marker);

    let marker_arg = marker.display().to_string();
    let mut command = Command::new("cmd");
    command.args(["/C", &format!("echo x > \"{marker_arg}\"")]);

    let cancel = AtomicBool::new(true);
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

#[test]
fn a_process_that_never_exits_is_killed_within_the_timeout() {
    let mut command = Command::new("cmd");
    command.args(["/C", "ping -n 60 127.0.0.1 >NUL"]);
    let started = Instant::now();
    let result = run_bounded(command, limits(Duration::from_millis(300)), None);
    let elapsed = started.elapsed();
    assert!(
        matches!(result, Err(RunError::TimedOut { .. })),
        "expected TimedOut, got {result:?}"
    );
    assert!(elapsed < Duration::from_secs(10), "took {elapsed:?}");
}

#[test]
fn a_process_that_exits_zero_well_within_the_timeout_succeeds() {
    let mut command = Command::new("cmd");
    command.args(["/C", "exit 0"]);
    let result = run_bounded(command, limits(Duration::from_secs(5)), None);
    assert!(result.is_ok(), "expected success, got {result:?}");
}

#[test]
fn a_process_that_exits_nonzero_fails_without_a_timeout_error() {
    let mut command = Command::new("cmd");
    command.args(["/C", "exit 1"]);
    let result = run_bounded(command, limits(Duration::from_secs(5)), None);
    assert!(
        matches!(result, Err(RunError::Failed { .. })),
        "expected Failed, got {result:?}"
    );
}

/// T076's pattern: two `.bat` files rather than one nested-quoted
/// command line, so no piece of `cmd` syntax here needs to survive a
/// quoting round-trip this environment cannot check before a real
/// Windows runner does.
#[test]
fn killing_the_group_on_windows_also_reaps_a_grandchild_on_timeout() {
    let temp_dir = std::env::temp_dir().join(format!(
        "arama-t088-runner-windows-grandchild-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();

    let heartbeat = temp_dir.join("heartbeat.txt");
    let grandchild_bat = temp_dir.join("grandchild.bat");
    let outer_bat = temp_dir.join("outer.bat");

    std::fs::write(
        &grandchild_bat,
        format!(
            ":loop\r\necho x>>\"{}\"\r\ngoto loop\r\n",
            heartbeat.display()
        ),
    )
    .unwrap();
    std::fs::write(
        &outer_bat,
        format!("cmd /C \"{}\"\r\n", grandchild_bat.display()),
    )
    .unwrap();

    let outer_bat_arg = outer_bat.display().to_string();
    let mut command = Command::new("cmd");
    command.args(["/C", outer_bat_arg.as_str()]);

    let result = run_bounded(command, limits(Duration::from_millis(500)), None);
    assert!(
        matches!(result, Err(RunError::TimedOut { .. })),
        "expected TimedOut, got {result:?}"
    );
    assert!(heartbeat.exists(), "the grandchild never wrote even once");

    let first_len = std::fs::metadata(&heartbeat).unwrap().len();
    std::thread::sleep(Duration::from_millis(250));
    let second_len = std::fs::metadata(&heartbeat).unwrap().len();
    let _ = std::fs::remove_dir_all(&temp_dir);

    assert_eq!(
        first_len, second_len,
        "the heartbeat file kept growing after the kill - the grandchild is still alive"
    );
}
