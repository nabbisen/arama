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
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn version_parser_requires_exact_tool_prefix() {
        assert_eq!(
            parse_version_token(b"ffmpeg version 8.1-static\n", "ffmpeg").unwrap(),
            "8.1-static"
        );
        assert!(parse_version_token(b"wrapper ffmpeg version 8.1\n", "ffmpeg").is_err());
        assert!(parse_version_token(b"ffprobe version 8.1\n", "ffmpeg").is_err());
    }

    #[cfg(unix)]
    fn probe_fixture(name: &str, script: &[u8]) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;

        let root = std::env::current_dir()
            .unwrap()
            .join("target/video-engine-probes")
            .join(format!("{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let executable = root.join("probe");
        std::fs::write(&executable, script).unwrap();
        let mut permissions = std::fs::metadata(&executable).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&executable, permissions).unwrap();
        executable
    }

    #[cfg(unix)]
    #[test]
    fn process_probe_times_out_without_waiting_for_child_completion() {
        let executable = probe_fixture("timeout", b"#!/bin/sh\nsleep 2\n");
        let started = Instant::now();
        let result = run_bounded_probe_with_cancellation(
            &executable,
            ProbePolicy {
                timeout: Duration::from_millis(30),
                poll_interval: Duration::from_millis(5),
            },
            None,
        );
        assert!(result.is_err());
        assert!(started.elapsed() < Duration::from_secs(1));
        std::fs::remove_dir_all(executable.parent().unwrap()).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn process_probe_rejects_output_over_limit_before_timeout() {
        let executable = probe_fixture(
            "output-limit",
            b"#!/bin/sh\nwhile :; do printf '0123456789abcdef'; done\n",
        );
        let started = Instant::now();
        let result = run_bounded_probe_with_cancellation(
            &executable,
            ProbePolicy {
                timeout: Duration::from_secs(2),
                poll_interval: Duration::from_millis(5),
            },
            None,
        );
        assert!(result.is_err());
        assert!(started.elapsed() < Duration::from_secs(1));
        std::fs::remove_dir_all(executable.parent().unwrap()).unwrap();
    }
}
