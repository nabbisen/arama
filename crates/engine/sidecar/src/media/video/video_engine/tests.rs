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
