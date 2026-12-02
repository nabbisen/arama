use std::time::Instant;

use arama_sidecar::media::video::video_engine::discovery::{
    FfmpegLocatorPolicy, StdCandidateFilesystem, normalize_auto_candidates,
};

/// RFC 039 Phase 0 — blocking measurement, not a regression guard. Times the
/// filesystem-only collection phase (`normalize_auto_candidates`) over the
/// runner's real, unstripped `PATH`, with the raw-entry and candidate caps
/// raised far past anything realistic so nothing here is capped by the value
/// this RFC is about to change — the point is to measure the uncapped cost,
/// not to exercise the current bound.
///
/// This phase never spawns a subprocess (`normalize_auto_candidates` only
/// canonicalizes and stats directories), so its timing is the filesystem
/// half of the two-part cost `max_raw_path_entries` gates: 2 syscalls per
/// raw entry during collection, independent of whether a later validation
/// pass would find a match.
#[test]
#[ignore = "owner-run native smoke; RFC 039 Phase 0 timing, not a pass/fail check"]
fn discovery_collection_phase_timing_over_real_path() {
    let path = std::env::var_os("PATH");
    let raw_entry_count = path
        .as_deref()
        .map(|value| std::env::split_paths(value).count())
        .unwrap_or(0);

    let policy = FfmpegLocatorPolicy {
        max_raw_path_entries: 10_000,
        max_path_candidates: 10_000,
        ..FfmpegLocatorPolicy::default()
    };
    let mut control = || Ok(());
    let mut filesystem = StdCandidateFilesystem;

    let started = Instant::now();
    let result =
        normalize_auto_candidates(path.as_deref(), None, policy, &mut control, &mut filesystem);
    let elapsed = started.elapsed();

    println!("NATIVE_SMOKE_TIMING_RAW_ENTRY_COUNT={raw_entry_count}");
    println!(
        "NATIVE_SMOKE_TIMING_CANDIDATE_COUNT={}",
        result.candidates.len()
    );
    println!(
        "NATIVE_SMOKE_TIMING_REJECTED_ENTRIES={}",
        result.rejected_entries
    );
    println!("NATIVE_SMOKE_TIMING_RAW_TRUNCATED={}", result.raw_truncated);
    println!(
        "NATIVE_SMOKE_TIMING_CANDIDATE_TRUNCATED={}",
        result.candidate_truncated
    );
    println!(
        "NATIVE_SMOKE_TIMING_FILESYSTEM_DIAGNOSTIC={:?}",
        result.filesystem_diagnostic
    );
    // Per-entry pass, deliberately not sharing normalize_auto_candidates'
    // early-return-on-error path, so a single failing entry does not stop
    // enumeration of the rest - this is diagnostic-only, characterizing a
    // finding, not exercising the production candidate-collection code.
    if let Some(path) = path.as_deref() {
        for (index, entry) in std::env::split_paths(path).enumerate() {
            match std::fs::canonicalize(&entry) {
                Ok(canonical) => match std::fs::metadata(&canonical) {
                    Ok(_) => {}
                    Err(error) => {
                        println!(
                            "NATIVE_SMOKE_TIMING_ENTRY_METADATA_ERROR index={index} kind={:?} entry={}",
                            error.kind(),
                            entry.display()
                        );
                    }
                },
                Err(error) => {
                    println!(
                        "NATIVE_SMOKE_TIMING_ENTRY_CANONICALIZE_ERROR index={index} kind={:?} entry={}",
                        error.kind(),
                        entry.display()
                    );
                }
            }
        }
    }
    println!(
        "NATIVE_SMOKE_TIMING_COLLECTION_PHASE_MS={}",
        elapsed.as_secs_f64() * 1000.0
    );
    if raw_entry_count > 0 {
        println!(
            "NATIVE_SMOKE_TIMING_PER_RAW_ENTRY_US={}",
            elapsed.as_secs_f64() * 1_000_000.0 / raw_entry_count as f64
        );
    }
}
