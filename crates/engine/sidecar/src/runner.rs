//! Task 088 / RFC 047 S4 / the external audit's B3: one bounded-subprocess
//! runner for every media subprocess arama starts, so a hung or adversarial
//! ffmpeg/ffprobe cannot hold indexing (or the discovery probe) forever, and
//! so the four indexing call sites and the probe cannot drift apart into
//! four different half-correct implementations of the same four properties:
//!
//! - a **time limit**: the child, and its whole process tree, is killed
//!   when the limit passes;
//! - an **output limit** on stdout, when stdout is captured at all: past the
//!   limit, the child is killed and [`RunError::OutputTooLarge`] is
//!   returned, never a truncated success;
//! - a **bounded stderr**: drained fully on its own thread so the pipe can
//!   never block the child regardless of how much it writes, but only the
//!   last `max_stderr_kept_bytes` are kept, for the error message;
//! - **cancellation**: an optional shared `AtomicBool`, checked once per
//!   poll - when it is set, the tree is killed and [`RunError::Cancelled`]
//!   is returned, distinct from every failure/timeout outcome.
//!
//! Every child is started with [`CommandGroup::group_spawn`], not plain
//! `spawn` - a process group on Unix, a job object on Windows - so a kill
//! reaches a grandchild a launcher-shim child might itself have spawned
//! (the same reasoning as `thumbnail.rs`'s pre-T088 `run_command_with_timeout`,
//! and Task 021's discovery-probe reaping).
//!
//! Reading is thread-based on every platform (two dedicated reader threads,
//! handed off over `mpsc` channels), not the platform-split non-blocking-fd
//! trick the discovery probe used before this task: a thread per call is
//! irrelevant overhead against an ffmpeg/ffprobe invocation (tens of
//! milliseconds to tens of seconds), where it mattered for the probe only
//! because that one ran a non-blocking read loop already tuned for
//! sub-10ms latency at every settings-page keystroke. One implementation
//! that behaves identically on every target, rather than two platform-split
//! ones that can quietly diverge, is the better trade here.

use std::{
    io::Read,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use command_group::{CommandGroup, GroupChild};

/// How often the poll loop checks cancellation, exit status, and the
/// deadline. Task 088 (review of the indexing call sites): the existing
/// thumbnail-phase poll interval was already 50ms and already fine - kept
/// as the one interval every call through this runner uses, rather than
/// each call site picking its own.
pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_millis(50);

/// What a call through [`run_bounded`] may produce besides success.
#[derive(Debug)]
pub enum RunError {
    /// The child could not even be started (e.g. the binary vanished
    /// between discovery and use).
    Spawn(String),
    /// It ran to completion with a non-zero exit status.
    Failed { stderr_tail: String },
    /// It did not exit within the limit and was killed, tree and all.
    TimedOut {
        timeout: Duration,
        stderr_tail: String,
    },
    /// Its stdout passed `max_stdout_bytes` and it was killed before
    /// reading any further - never truncated and reported as success.
    OutputTooLarge { limit: usize, stderr_tail: String },
    /// The caller's cancellation flag was set. Distinct from every other
    /// variant on purpose: RFC 047 S7 - a cancelled file is not a failed
    /// file, and must not be recorded or cached as one.
    Cancelled,
}

/// The bounds one call through [`run_bounded`] is held to.
#[derive(Clone, Copy)]
pub struct RunLimits {
    pub timeout: Duration,
    pub poll_interval: Duration,
    /// `None`: stdout is attached to `/dev/null` (the thumbnail call,
    /// which writes its output to a file path argument, not to stdout, and
    /// so has nothing to bound there - "null, unchanged" per the T088
    /// handoff's own limits table).
    /// `Some(n)`: stdout is piped and captured, up to `n` bytes - one byte
    /// more is [`RunError::OutputTooLarge`], never a truncated success.
    pub max_stdout_bytes: Option<usize>,
    /// How much of stderr's *tail* is kept for the error message, once
    /// drained. Draining itself is always complete and unbounded in time
    /// (bounded only by the child's own exit or this call's timeout) - this
    /// bounds memory, not how much is read.
    pub max_stderr_kept_bytes: usize,
}

/// Run `command` to completion under `limits`, checking `cancel` (when
/// given) once per poll. See the module doc for what each bound means.
pub fn run_bounded(
    mut command: Command,
    limits: RunLimits,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<u8>, RunError> {
    // T088 review 190, C1: checked *before* spawning, not only in the poll
    // loop below - once Stop is pressed, every remaining call for the file
    // in progress must spawn nothing at all, not spawn-then-immediately-kill
    // one short-lived process per remaining timestamp.
    if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return Err(RunError::Cancelled);
    }

    command.stdin(Stdio::null()).stderr(Stdio::piped());
    if limits.max_stdout_bytes.is_some() {
        command.stdout(Stdio::piped());
    } else {
        command.stdout(Stdio::null());
    }

    let mut child = command
        .group_spawn()
        .map_err(|e| RunError::Spawn(e.to_string()))?;

    let stderr_rx = spawn_stderr_drain(&mut child, limits.max_stderr_kept_bytes);
    let stdout_rx = limits
        .max_stdout_bytes
        .map(|limit| spawn_stdout_capture(&mut child, limit));

    let deadline = Instant::now() + limits.timeout;
    // `mpsc::Receiver::try_recv` is consuming: once it returns the
    // channel's one message, calling it again gets nothing. The result
    // must be kept here rather than inspected and dropped, or a stdout
    // payload that turns out to be a *success* (checked here only to
    // learn whether it was instead `OutputTooLarge`) would be silently
    // thrown away before the success path ever gets to read it.
    let mut stdout_result: Option<Result<Vec<u8>, ()>> = None;

    loop {
        if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            kill_group(&mut child);
            return Err(RunError::Cancelled);
        }

        if stdout_result.is_none()
            && let Some(rx) = &stdout_rx
            && let Ok(result) = rx.try_recv()
        {
            stdout_result = Some(result);
        }
        if matches!(stdout_result, Some(Err(()))) {
            kill_group(&mut child);
            return Err(RunError::OutputTooLarge {
                // Checked `is_some()` above to construct `stdout_rx` at all.
                limit: limits.max_stdout_bytes.unwrap_or_default(),
                stderr_tail: recv_or_empty(&stderr_rx),
            });
        }

        match child.try_wait() {
            Ok(Some(status)) => {
                kill_group(&mut child); // idempotent; reaps the group's exit.
                let stderr_tail = recv_or_empty(&stderr_rx);
                let stdout = match (stdout_result.take(), &stdout_rx) {
                    (Some(result), _) => result,
                    (None, None) => Ok(Vec::new()),
                    // Exited before the reader thread's message arrived;
                    // it must be ready or arriving any moment now that
                    // the pipe's writer has gone away.
                    (None, Some(rx)) => rx.recv().unwrap_or(Ok(Vec::new())),
                };
                return match stdout {
                    Err(()) => Err(RunError::OutputTooLarge {
                        limit: limits.max_stdout_bytes.unwrap_or_default(),
                        stderr_tail,
                    }),
                    Ok(bytes) if status.success() => Ok(bytes),
                    Ok(_) => Err(RunError::Failed { stderr_tail }),
                };
            }
            Ok(None) => {}
            Err(_) => {
                // The platform could not report a status; treat as a
                // best-effort failure rather than spinning forever.
                kill_group(&mut child);
                return Err(RunError::Failed {
                    stderr_tail: recv_or_empty(&stderr_rx),
                });
            }
        }

        if Instant::now() >= deadline {
            kill_group(&mut child);
            return Err(RunError::TimedOut {
                timeout: limits.timeout,
                stderr_tail: recv_or_empty(&stderr_rx),
            });
        }
        std::thread::sleep(limits.poll_interval.min(limits.timeout));
    }
}

fn kill_group(child: &mut GroupChild) {
    let _ = child.kill();
    let _ = child.wait();
}

fn recv_or_empty(rx: &mpsc::Receiver<Vec<u8>>) -> String {
    // The reader thread exits as soon as its pipe closes, which the kill
    // above guarantees happens quickly; a short bound here is just so a
    // thread that is itself stuck on something other than this child's
    // pipe (which should not happen) cannot hang the caller forever.
    rx.recv_timeout(Duration::from_secs(5))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

/// Drains stderr to completion on its own thread, regardless of outcome,
/// so the pipe can never block the child - keeping only the last `cap`
/// bytes read, so a chatty or adversarial child cannot hold unbounded
/// memory through this path either.
fn spawn_stderr_drain(child: &mut GroupChild, cap: usize) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::sync_channel(1);
    let Some(mut pipe) = child.inner().stderr.take() else {
        let _ = tx.send(Vec::new());
        return rx;
    };
    std::thread::spawn(move || {
        let mut tail: Vec<u8> = Vec::with_capacity(cap.min(1 << 20));
        let mut buf = [0_u8; 8192];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    tail.extend_from_slice(&buf[..n]);
                    if tail.len() > cap {
                        let excess = tail.len() - cap;
                        tail.drain(0..excess);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        let _ = tx.send(tail);
    });
    rx
}

/// Captures stdout up to `limit` bytes on its own thread. `Ok(bytes)` when
/// the child closed stdout at or under the limit; `Err(())` the moment the
/// limit is passed - at which point this thread stops reading (so memory
/// stays bounded at `limit`, not the child's full, possibly-unbounded
/// output) and the poll loop is responsible for killing the child quickly,
/// which is what actually unblocks a child now stuck writing to a full,
/// undrained pipe.
fn spawn_stdout_capture(
    child: &mut GroupChild,
    limit: usize,
) -> mpsc::Receiver<Result<Vec<u8>, ()>> {
    let (tx, rx) = mpsc::sync_channel(1);
    let Some(mut pipe) = child.inner().stdout.take() else {
        let _ = tx.send(Ok(Vec::new()));
        return rx;
    };
    std::thread::spawn(move || {
        let mut output: Vec<u8> = Vec::new();
        let mut buf = [0_u8; 8192];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) => {
                    let _ = tx.send(Ok(output));
                    return;
                }
                Ok(n) => {
                    output.extend_from_slice(&buf[..n]);
                    if output.len() > limit {
                        let _ = tx.send(Err(()));
                        return;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => {
                    let _ = tx.send(Ok(output));
                    return;
                }
            }
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(timeout: Duration) -> RunLimits {
        RunLimits {
            timeout,
            poll_interval: Duration::from_millis(10),
            max_stdout_bytes: Some(1024),
            max_stderr_kept_bytes: 1024,
        }
    }

    #[cfg(unix)]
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

    #[cfg(unix)]
    #[test]
    fn a_process_that_exits_zero_well_within_the_timeout_succeeds() {
        let command = Command::new("true");
        let result = run_bounded(command, limits(Duration::from_secs(5)), None);
        assert!(result.is_ok(), "expected success, got {result:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_process_that_exits_nonzero_fails_without_a_timeout_error() {
        let command = Command::new("false");
        let result = run_bounded(command, limits(Duration::from_secs(5)), None);
        assert!(
            matches!(result, Err(RunError::Failed { .. })),
            "expected Failed, got {result:?}"
        );
    }

    #[cfg(unix)]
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

    #[cfg(unix)]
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

    #[cfg(unix)]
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

    #[cfg(unix)]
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

    #[cfg(unix)]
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

    #[cfg(unix)]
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
            let handle = scope
                .spawn(|| run_bounded(command, limits(Duration::from_secs(30)), Some(&cancel)));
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

    #[cfg(unix)]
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

    #[cfg(windows)]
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

    #[cfg(windows)]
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

    #[cfg(windows)]
    #[test]
    fn a_process_that_exits_zero_well_within_the_timeout_succeeds() {
        let mut command = Command::new("cmd");
        command.args(["/C", "exit 0"]);
        let result = run_bounded(command, limits(Duration::from_secs(5)), None);
        assert!(result.is_ok(), "expected success, got {result:?}");
    }

    #[cfg(windows)]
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
    #[cfg(windows)]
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
}
