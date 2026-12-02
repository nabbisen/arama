use std::time::Instant;

use arama_env::ffmpeg_location::FfmpegLocationPreference;
use arama_sidecar::media::video::video_engine::discovery::{
    DiscoverySource, FfmpegDiscoveryEvent, FfmpegDiscoveryOutcome, FfmpegDiscoveryRuntime,
    FfmpegLocatorPolicy,
};

/// RFC 039 Phase 0 — the full-pipeline counterpart to the collection-phase
/// measurement above. Uses the same PATH-stripped precondition as
/// `discovery_finds_a_pair_off_path` (the workflow strips the installed
/// pair from PATH before this runs), so every candidate takes the cheap
/// "not found" path through validation (filesystem only, no subprocess) —
/// this measures the worst-case-for-timeout shape a raised cap would
/// produce: scanning every real raw PATH entry to a confident `Missing`
/// rather than truncating early, with `max_raw_path_entries` raised high
/// enough that the current default cannot mask the true entry count.
#[test]
#[ignore = "owner-run native smoke; RFC 039 Phase 0 timing, requires PATH stripped like discovery_finds_a_pair_off_path"]
fn discovery_full_attempt_timing_over_real_path() {
    let policy = FfmpegLocatorPolicy {
        max_raw_path_entries: 512,
        ..FfmpegLocatorPolicy::default()
    };
    let runtime = FfmpegDiscoveryRuntime::new(policy);
    let ticket = runtime.request(FfmpegLocationPreference::Auto);
    let async_runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("build smoke runtime");

    let started = Instant::now();
    assert!(matches!(
        async_runtime.block_on(ticket.next()),
        Some(FfmpegDiscoveryEvent::Started(1))
    ));
    let Some(FfmpegDiscoveryEvent::Published(publication)) = async_runtime.block_on(ticket.next())
    else {
        panic!("auto discovery did not publish a terminal outcome");
    };
    let elapsed = started.elapsed();

    println!(
        "NATIVE_SMOKE_TIMING_FULL_ATTEMPT_MS={}",
        elapsed.as_secs_f64() * 1000.0
    );
    println!(
        "NATIVE_SMOKE_TIMING_FULL_ATTEMPT_OUTCOME={:?}",
        publication.outcome
    );
    if let FfmpegDiscoveryOutcome::Ready { source, .. } = &publication.outcome {
        assert_ne!(
            *source,
            DiscoverySource::AutoPath,
            "resolved via a bare PATH scan despite PATH being stripped - the \
             precondition this timing measurement depends on was not met"
        );
    }
}
