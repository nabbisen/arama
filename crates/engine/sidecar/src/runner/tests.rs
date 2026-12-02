use std::time::Duration;

use super::RunLimits;

#[cfg(unix)]
mod unix_basic;
#[cfg(unix)]
mod unix_cancellation;
#[cfg(unix)]
mod unix_output_limits;
#[cfg(windows)]
mod windows;

fn limits(timeout: Duration) -> RunLimits {
    RunLimits {
        timeout,
        poll_interval: Duration::from_millis(10),
        max_stdout_bytes: Some(1024),
        max_stderr_kept_bytes: 1024,
    }
}
