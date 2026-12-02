//! Validated external `ffmpeg` / `ffprobe` authority and bounded probing.
//!
//! arama never downloads or installs these executables. Discovery validates a
//! user-managed compatible pair before producing [`FfmpegToolchain`].

pub mod discovery;

use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use anyhow::Context;

use crate::runner::{self, RunError, RunLimits};

#[cfg(not(windows))]
pub(super) mod bin_name {
    pub const FFMPEG: &str = "ffmpeg";
    pub const FFPROBE: &str = "ffprobe";
}
#[cfg(windows)]
pub(super) mod bin_name {
    pub const FFMPEG: &str = "ffmpeg.exe";
    pub const FFPROBE: &str = "ffprobe.exe";
}

pub(super) const PROBE_POLL_INTERVAL: Duration = Duration::from_millis(10);
const MAX_PROBE_OUTPUT: u64 = 64 * 1024;

/// A concrete pair that passed compatibility validation.
///
/// Paths are private so callers cannot manufacture authority around an
/// unvalidated or mixed pair. Long-running work clones this value once at task
/// creation and does not rediscover executables mid-task.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FfmpegToolchain {
    pub(super) ffmpeg: PathBuf,
    pub(super) ffprobe: PathBuf,
}

impl FfmpegToolchain {
    /// Test-only: builds a toolchain pointing at arbitrary paths, bypassing
    /// the real pair-compatibility discovery. T088 review 190, C1: lets a
    /// dependent crate's tests exercise cancellation against a stand-in
    /// command (`sh`/`cmd`), never a real ffmpeg/ffprobe, without widening
    /// this type's fields beyond `pub(super)` for production code.
    #[cfg(feature = "test-util")]
    pub fn for_test(ffmpeg: PathBuf, ffprobe: PathBuf) -> Self {
        Self { ffmpeg, ffprobe }
    }

    pub fn ffmpeg(&self) -> Command {
        Command::new(&self.ffmpeg)
    }

    pub fn ffprobe(&self) -> Command {
        Command::new(&self.ffprobe)
    }

    pub fn ffmpeg_path(&self) -> &Path {
        &self.ffmpeg
    }

    pub fn ffprobe_path(&self) -> &Path {
        &self.ffprobe
    }
}

#[derive(Clone, Copy)]
pub(super) struct ProbePolicy {
    pub timeout: Duration,
    pub poll_interval: Duration,
}

pub(super) fn run_bounded_probe_with_cancellation(
    executable: &Path,
    policy: ProbePolicy,
    cancellation: Option<&std::sync::atomic::AtomicBool>,
) -> anyhow::Result<Vec<u8>> {
    let mut command = Command::new(executable);
    command.arg("-version");

    runner::run_bounded(
        command,
        RunLimits {
            timeout: policy.timeout,
            poll_interval: policy.poll_interval,
            max_stdout_bytes: Some(MAX_PROBE_OUTPUT as usize),
            // The probe's callers (`parse_version_token`) never read
            // stderr - this only has to be non-zero so a failing probe's
            // error message can quote something.
            max_stderr_kept_bytes: 4 * 1024,
        },
        cancellation,
    )
    .map_err(|err| match err {
        RunError::Spawn(message) => {
            anyhow::anyhow!("failed to start {}: {message}", executable.display())
        }
        RunError::Cancelled => anyhow::anyhow!("version probe cancelled"),
        RunError::TimedOut { .. } => {
            anyhow::anyhow!("version probe timed out for {}", executable.display())
        }
        RunError::OutputTooLarge { .. } => {
            anyhow::anyhow!("version output exceeded limit for {}", executable.display())
        }
        RunError::Failed { stderr_tail } => anyhow::anyhow!(
            "version probe failed for {}: {stderr_tail}",
            executable.display()
        ),
    })
}

pub(super) fn parse_version_token(output: &[u8], tool_name: &str) -> anyhow::Result<String> {
    let output = std::str::from_utf8(output).context("version output was not UTF-8")?;
    let first_line = output.lines().next().context("version output was empty")?;
    let prefix = format!("{tool_name} version ");
    first_line
        .strip_prefix(&prefix)
        .and_then(|rest| rest.split_whitespace().next())
        .filter(|token| !token.is_empty())
        .map(ToOwned::to_owned)
        .context("version output had an unexpected format")
}

#[cfg(test)]
mod tests;
