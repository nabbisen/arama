use std::path::PathBuf;

use arama_sidecar::media::video::video_engine::discovery::{FfmpegDiscoveryOutcome, PairIssue};

use super::{AiSettings, FfmpegLocationPreference, FfmpegState};

#[test]
fn candidate_failure_keeps_the_exact_prior_typed_authority_view() {
    let prior = FfmpegLocationPreference::SelectedDirectory(PathBuf::from("/prior"));
    let candidate = FfmpegLocationPreference::SelectedDirectory(PathBuf::from("/candidate"));
    let mut settings = AiSettings::new(prior.clone());
    settings.set_ffmpeg_outcome(
        prior.clone(),
        &FfmpegDiscoveryOutcome::LegacyLocationExcluded,
    );
    settings.set_ffmpeg_candidate_failure(
        &candidate,
        &FfmpegDiscoveryOutcome::InvalidPair(PairIssue::MissingMember),
    );

    assert_eq!(settings.ffmpeg_preference, prior);
    assert_eq!(settings.ffmpeg_state, FfmpegState::LegacyExcluded);
    assert_eq!(
        settings.candidate_failure,
        Some((PathBuf::from("/candidate"), FfmpegState::InvalidPair))
    );
}
