use super::*;

#[test]
fn parse_duration_rejects_non_finite_values() {
    for raw in ["nan", "NaN", "inf", "-inf", "infinity"] {
        assert!(
            parse_duration(raw).is_err(),
            "'{raw}' should be rejected as non-finite"
        );
    }
}

#[test]
fn parse_duration_rejects_non_positive_values() {
    for raw in ["0", "0.0", "-1.5"] {
        assert!(
            parse_duration(raw).is_err(),
            "'{raw}' should be rejected as non-positive"
        );
    }
}

#[test]
fn parse_duration_accepts_a_normal_value() {
    assert_eq!(parse_duration("123.45").unwrap(), 123.45);
}

// T088 review 190, C1: both extractor loops must stop at the first
// `Cancelled` result rather than keep calling the runner (and, before
// this fix, keep spawning a short-lived ffmpeg) for every remaining
// timestamp. These use a stand-in script, never a real ffmpeg, that
// appends a line to a counter file on every invocation, so the number
// of lines left afterwards is exactly the number of times the loop
// actually called into the runner.

#[cfg(unix)]
fn write_counting_stand_in(script: &std::path::Path, counter: &std::path::Path, sleep_secs: f64) {
    use std::{fs, os::unix::fs::PermissionsExt};
    fs::write(
        script,
        format!("#!/bin/sh\necho x >> {counter:?}\nsleep {sleep_secs}\nexit 1\n"),
    )
    .unwrap();
    fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(windows)]
fn write_counting_stand_in(script: &std::path::Path, counter: &std::path::Path, sleep_secs: f64) {
    // ping's delay is in whole seconds; `n+1` pings sleep for about `n`
    // seconds, the same trick `video_engine.rs`'s own Windows timeout
    // test uses.
    let pings = sleep_secs.ceil() as u32 + 1;
    std::fs::write(
        script,
        format!(
            "@echo off\r\necho x>>\"{}\"\r\nping -n {pings} 127.0.0.1 >NUL\r\nexit /b 1\r\n",
            counter.display()
        ),
    )
    .unwrap();
}

fn invocation_count(counter: &std::path::Path) -> usize {
    std::fs::read_to_string(counter)
        .unwrap_or_default()
        .lines()
        .count()
}

#[test]
fn extract_video_frames_report_stops_calling_after_the_first_cancellation() {
    let dir = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    let script = dir.path().join("ffmpeg-stand-in.sh");
    #[cfg(windows)]
    let script = dir.path().join("ffmpeg-stand-in.bat");
    let counter = dir.path().join("invocations.txt");
    // Long enough that the poll loop (50ms interval) observes
    // cancellation mid-run rather than the call finishing first.
    write_counting_stand_in(&script, &counter, 0.3);

    let toolchain = FfmpegToolchain::for_test(script.clone(), script.clone());
    let extractor = VideoExtractor::new(VideoSimilarityConfig::default(), toolchain);
    let cancel = AtomicBool::new(false);
    let timestamps = [0.0_f64, 1.0, 2.0, 3.0, 4.0];

    let report = std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            extractor.extract_video_frames_report(
                Path::new("irrelevant.mp4"),
                &timestamps,
                Some(&cancel),
            )
        });
        std::thread::sleep(Duration::from_millis(80));
        cancel.store(true, Ordering::Release);
        handle.join().unwrap()
    });

    assert!(report.frames.is_empty());
    // At most one, not exactly one: on a slow runner the cancellation can
    // kill the first invocation before it records itself. Five would mean
    // one invocation per remaining timestamp, which is the regression.
    let invocations = invocation_count(&counter);
    assert!(
        invocations <= 1,
        "expected at most one stand-in invocation - the one already running when \
         cancellation landed - not one per remaining timestamp; got {invocations}"
    );
}

#[test]
fn extract_audio_segments_direct_report_stops_calling_after_the_first_cancellation() {
    let dir = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    let script = dir.path().join("ffmpeg-stand-in.sh");
    #[cfg(windows)]
    let script = dir.path().join("ffmpeg-stand-in.bat");
    let counter = dir.path().join("invocations.txt");
    write_counting_stand_in(&script, &counter, 0.3);

    let toolchain = FfmpegToolchain::for_test(script.clone(), script.clone());
    let extractor = VideoExtractor::new(VideoSimilarityConfig::default(), toolchain);
    let cancel = AtomicBool::new(false);
    let start_times = [0.0_f64, 1.0, 2.0, 3.0, 4.0];

    let report = std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            extractor.extract_audio_segments_direct_report(
                Path::new("irrelevant.mp4"),
                &start_times,
                1.0,
                16_000,
                Some(&cancel),
            )
        });
        std::thread::sleep(Duration::from_millis(80));
        cancel.store(true, Ordering::Release);
        handle.join().unwrap()
    });

    assert!(report.segments.is_empty());
    // At most one, not exactly one: on a slow runner the cancellation can
    // kill the first invocation before it records itself. Five would mean
    // one invocation per remaining start time, which is the regression.
    let invocations = invocation_count(&counter);
    assert!(
        invocations <= 1,
        "expected at most one stand-in invocation - the one already running when \
         cancellation landed - not one per remaining start time; got {invocations}"
    );
}
