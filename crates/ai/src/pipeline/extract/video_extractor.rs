use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use anyhow::{Context, anyhow};
use arama_sidecar::{
    media::video::video_engine::FfmpegToolchain,
    runner::{self, DEFAULT_POLL_INTERVAL, RunError, RunLimits},
};

use crate::{
    config::video_similarity_config::VideoSimilarityConfig,
    pipeline::extract::video_extractor::{
        audio_segment::RawAudioSegment, image_frame::RawVideoFrame,
    },
};

pub mod audio_segment;
pub mod image_frame;

/// Task 088: `get_duration`'s ffprobe call should report back almost
/// instantly on any valid file (it reads only the container header, not
/// the media itself) - bounds the pathological case (a crafted or
/// corrupt file ffprobe hangs trying to parse) without second-guessing a
/// slow disk.
const DURATION_PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// `format=duration` prints one float, e.g. "123.456789\n" - a handful of
/// bytes. Generous headroom, not a tight fit.
const DURATION_PROBE_MAX_STDOUT_BYTES: usize = 4 * 1024;
/// Task 088: same bound as a thumbnail extract (`thumbnail.rs`'s
/// `FFMPEG_TIMEOUT`) - a single-frame seek-and-scale from a local file is
/// ordinarily sub-second.
const FRAME_SEEK_TIMEOUT: Duration = Duration::from_secs(30);
/// Task 088: an audio window's raw-PCM decode is proportionally more work
/// than a single frame grab but still ordinarily well under a second per
/// requested window; kept equal to the frame bound rather than inventing
/// a second number with no measurement to justify a different one.
const AUDIO_SEGMENT_TIMEOUT: Duration = Duration::from_secs(30);
/// Kept stderr on any of the three extractor calls' failures - generous
/// enough for ffmpeg/ffprobe's usual diagnostic output, bounded so a
/// flooding child cannot hold unbounded memory through this path.
const EXTRACTOR_STDERR_KEPT_BYTES: usize = 16 * 1024;
/// Task 088: measured against a synthetic fixture video, 48 (start,
/// duration) combinations spanning the whole clip - ffmpeg's f32le PCM
/// output for a requested window was never *more* than
/// `duration * sample_rate` samples; only ever exactly that, or short (by
/// up to a few thousand samples at the very start of the file, from
/// decoder/stream priming, or by running past the clip's own end). No
/// overshoot was ever observed, so this margin covers no measured case -
/// it is defensive headroom for a sample rate or codec path this
/// project's own fixture does not exercise, kept small because nothing
/// measured calls for more.
const AUDIO_SEGMENT_OUTPUT_MARGIN_SAMPLES: usize = 64;

fn extractor_error(call: &str, path: &Path, err: RunError) -> anyhow::Error {
    match err {
        RunError::Spawn(message) => {
            anyhow!("{call} failed to start for {}: {message}", path.display())
        }
        RunError::Failed { stderr_tail } => {
            anyhow!("{call} failed for {}: {stderr_tail}", path.display())
        }
        RunError::TimedOut {
            timeout,
            stderr_tail,
        } => anyhow!(
            "{call} did not finish for {} within {}s and was killed; stderr: {stderr_tail}",
            path.display(),
            timeout.as_secs()
        ),
        RunError::OutputTooLarge { limit, stderr_tail } => anyhow!(
            "{call} exceeded its {limit}-byte output bound for {}; stderr: {stderr_tail}",
            path.display()
        ),
        // The caller checks the cancellation flag itself (RFC 047 S7: a
        // cancelled file must not be recorded as a failed one) - this
        // message only matters if it is logged incidentally before that
        // check runs.
        RunError::Cancelled => anyhow!("{call} cancelled for {}", path.display()),
    }
}

pub struct VideoExtractor {
    cfg: VideoSimilarityConfig,
    toolchain: FfmpegToolchain,
}

pub struct VideoFrameExtraction {
    pub frames: Vec<RawVideoFrame>,
    pub failures: usize,
}

pub struct AudioSegmentExtraction {
    pub segments: Vec<RawAudioSegment>,
    pub failures: usize,
}

impl VideoExtractor {
    pub fn new(cfg: VideoSimilarityConfig, toolchain: FfmpegToolchain) -> Self {
        Self { cfg, toolchain }
    }

    pub(crate) fn ffmpeg_path(&self) -> &Path {
        self.toolchain.ffmpeg_path()
    }

    // Video duration.

    /// Get video duration in seconds with ffprobe.
    ///
    /// Uses ffprobe from arama's validated paired toolchain. `cancel`,
    /// when given, is checked by the runner on every poll (Task 088).
    pub fn get_duration(&self, path: &Path, cancel: Option<&AtomicBool>) -> anyhow::Result<f64> {
        let mut command = self.toolchain.ffprobe();
        command.args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            path.to_string_lossy().as_ref(),
        ]);

        let stdout = runner::run_bounded(
            command,
            RunLimits {
                timeout: DURATION_PROBE_TIMEOUT,
                poll_interval: DEFAULT_POLL_INTERVAL,
                max_stdout_bytes: Some(DURATION_PROBE_MAX_STDOUT_BYTES),
                max_stderr_kept_bytes: EXTRACTOR_STDERR_KEPT_BYTES,
            },
            cancel,
        )
        .map_err(|err| extractor_error("ffprobe duration", path, err))?;

        let stdout = String::from_utf8_lossy(&stdout);
        parse_duration(stdout.trim())
    }

    // Video frames.

    /// Extract frames at the requested timestamps using individual seeks.
    ///
    /// With input-side `-ss`, ffmpeg performs GOP-level fast seeks, so decode
    /// cost is roughly constant regardless of whether the timestamp is near the
    /// beginning or middle of a long video.
    pub fn extract_video_frames_report(
        &self,
        path: &Path,
        timestamps: &[f64],
        cancel: Option<&AtomicBool>,
    ) -> VideoFrameExtraction {
        let size = self.cfg.clip_image_size;
        let mut frames = Vec::with_capacity(timestamps.len());
        let mut failures = 0;

        for &ts in timestamps {
            // T088 review 190, C1: stop at the first sign of cancellation
            // rather than spawning (and immediately killing) one ffmpeg per
            // remaining timestamp. The caller re-checks this same flag
            // after this report comes back (RFC 047 S7), so breaking here
            // changes nothing about correctness - only how many processes
            // a cancelled file spawns on its way out.
            if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                break;
            }
            match self.seek_single_frame(path, ts, size, cancel) {
                Ok(Some(f)) => frames.push(f),
                Ok(None) => failures += 1,
                Err(_) => failures += 1,
            }
        }

        VideoFrameExtraction { frames, failures }
    }

    fn seek_single_frame(
        &self,
        path: &Path,
        timestamp: f64,
        size: usize,
        cancel: Option<&AtomicBool>,
    ) -> anyhow::Result<Option<RawVideoFrame>> {
        let scale = format!("{}:{}", size, size);

        let mut command = self.toolchain.ffmpeg();
        command.args([
            "-ss",
            &timestamp.to_string(),
            "-i",
            path.to_string_lossy().as_ref(),
            "-vframes",
            "1",
            "-vf",
            &format!("scale={}", scale),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ]);

        // Task 040 (audit A4) + Task 088: exactly `size * size * 3` bytes
        // is a usable frame; one byte more is already invalid (the next
        // check below would reject it anyway) and is now rejected by the
        // runner itself before it is even fully buffered, rather than
        // after an unbounded read.
        let data = match runner::run_bounded(
            command,
            RunLimits {
                timeout: FRAME_SEEK_TIMEOUT,
                poll_interval: DEFAULT_POLL_INTERVAL,
                max_stdout_bytes: Some(size * size * 3),
                max_stderr_kept_bytes: EXTRACTOR_STDERR_KEPT_BYTES,
            },
            cancel,
        ) {
            Ok(data) => data,
            Err(RunError::OutputTooLarge { .. }) => return Ok(None),
            Err(err) => return Err(extractor_error("ffmpeg frame seek", path, err)),
        };

        // Task 040 (audit A4): a truncated pipe is not empty, but it is
        // still not a usable frame - `frames_to_tensor` indexes on the
        // assumption that `data.len() == size * size * 3`, so anything
        // else is rejected here, at the point the invariant is created,
        // and counted as a failure exactly as an empty read already is.
        if data.is_empty() || data.len() != size * size * 3 {
            return Ok(None);
        }

        Ok(Some(RawVideoFrame {
            timestamp_secs: timestamp,
            width: size as u32,
            height: size as u32,
            data,
        }))
    }

    // Audio segments.

    /// Extract audio segments by seeking directly to each timestamp.
    ///
    /// This decodes only the needed seconds. It starts ffmpeg once per segment,
    /// but each invocation decodes a small window, which is cheaper than
    /// decoding every window in one large pass.
    pub fn extract_audio_segments_direct_report(
        &self,
        path: &Path,
        start_times: &[f64],
        duration_secs: f64,
        sample_rate: u32,
        cancel: Option<&AtomicBool>,
    ) -> AudioSegmentExtraction {
        let mut segments = Vec::with_capacity(start_times.len());
        let mut failures = 0;
        for &start in start_times {
            // T088 review 190, C1: same reasoning as the frame loop above.
            if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                break;
            }
            match self.extract_one_audio_segment(path, start, duration_secs, sample_rate, cancel) {
                Ok(segment) if !segment.samples.is_empty() => segments.push(segment),
                Ok(_) => failures += 1,
                Err(_) => failures += 1,
            }
        }
        AudioSegmentExtraction { segments, failures }
    }

    fn extract_one_audio_segment(
        &self,
        path: &Path,
        start: f64,
        duration: f64,
        sample_rate: u32,
        cancel: Option<&AtomicBool>,
    ) -> anyhow::Result<RawAudioSegment> {
        let mut command = self.toolchain.ffmpeg();
        command.args([
            "-ss",
            &start.to_string(),
            "-i",
            path.to_string_lossy().as_ref(),
            "-t",
            &duration.to_string(),
            "-vn", // Ignore the video track.
            "-acodec",
            "pcm_f32le", // Convert directly to f32LE PCM.
            "-ar",
            &sample_rate.to_string(),
            "-ac",
            "1", // Mono.
            "-f",
            "f32le",
            "pipe:1",
        ]);

        // f32 mono PCM: 4 bytes/sample, `duration * sample_rate` samples.
        // `AUDIO_SEGMENT_OUTPUT_MARGIN_SAMPLES` covers ffmpeg rounding the
        // requested window to the nearest sample at its edges (measured
        // against the fixture, T088's own evidence) - the bound otherwise
        // rejects an honest, correctly-sized segment as "too large".
        let expected_samples = (duration * sample_rate as f64).ceil() as usize;
        let max_stdout_bytes =
            (expected_samples + AUDIO_SEGMENT_OUTPUT_MARGIN_SAMPLES).saturating_mul(4);

        let data = match runner::run_bounded(
            command,
            RunLimits {
                timeout: AUDIO_SEGMENT_TIMEOUT,
                poll_interval: DEFAULT_POLL_INTERVAL,
                max_stdout_bytes: Some(max_stdout_bytes),
                max_stderr_kept_bytes: EXTRACTOR_STDERR_KEPT_BYTES,
            },
            cancel,
        ) {
            Ok(data) => data,
            Err(err) => return Err(extractor_error("ffmpeg audio segment", path, err)),
        };

        if data.is_empty() {
            return Ok(RawAudioSegment {
                start_secs: 0.0,
                sample_rate: 0,
                samples: vec![],
            });
        }

        let samples: Vec<f32> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();

        Ok(RawAudioSegment {
            start_secs: start,
            sample_rate,
            samples,
        })
    }
}

/// Parses ffprobe's duration output, rejecting anything that is not a
/// finite, positive number of seconds.
///
/// Task 040 (audit A3): `f64::from_str` accepts `nan`, `inf` and `-inf`
/// without error, and a `nan` duration reaching
/// `VideoSimilarityConfig::compute_sample_timestamps`'s `partial_cmp(...).unwrap()`
/// panics - inside the indexing task, on a path fed by a user-nominated
/// ffprobe binary (RFC 032). The guard stops the bad value at this
/// boundary, before it can reach any caller; a separate fix switches that
/// sort to `f64::total_cmp`, which stops the same panic class regardless
/// of how a non-finite value might reach it in the future.
fn parse_duration(raw: &str) -> anyhow::Result<f64> {
    let duration: f64 = raw
        .parse()
        .with_context(|| format!("Failed to parse duration: '{raw}'"))?;
    if !duration.is_finite() || duration <= 0.0 {
        anyhow::bail!("ffprobe returned a non-finite or non-positive duration: '{raw}'");
    }
    Ok(duration)
}

#[cfg(test)]
mod tests {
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
    fn write_counting_stand_in(
        script: &std::path::Path,
        counter: &std::path::Path,
        sleep_secs: f64,
    ) {
        use std::{fs, os::unix::fs::PermissionsExt};
        fs::write(
            script,
            format!("#!/bin/sh\necho x >> {counter:?}\nsleep {sleep_secs}\nexit 1\n"),
        )
        .unwrap();
        fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(windows)]
    fn write_counting_stand_in(
        script: &std::path::Path,
        counter: &std::path::Path,
        sleep_secs: f64,
    ) {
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
}
