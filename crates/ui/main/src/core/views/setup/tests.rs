use arama_ai::model::model_container::{clip, wav2vec2};

use crate::components::setup::downloader::{
    Downloader,
    config::DownloaderConfig,
    message as downloader_message,
    state::{DownloadBytes, DownloadProgress, DownloadState},
};

use super::{DiskStatus, Setup, message::Message, setup_configs};

fn external_ffmpeg_setup(
    clip_state: DownloadState,
    wav2vec2_state: DownloadState,
    is_downloading: bool,
) -> Setup {
    let states = setup_configs()
        .into_iter()
        .map(|config| {
            let state = match &config {
                DownloaderConfig::AiModel(model) if model.name() == clip::model().name() => {
                    clip_state.clone()
                }
                DownloaderConfig::AiModel(model) if model.name() == wav2vec2::model().name() => {
                    wav2vec2_state.clone()
                }
                DownloaderConfig::Ffmepg => DownloadState::ExternalRequired,
                DownloaderConfig::AiModel(_) => unreachable!("unexpected setup model"),
            };
            (config, state)
        })
        .collect();
    let downloader = Downloader::from_states_for_test(states, is_downloading);
    let ready = downloader.requirements_ready();
    Setup {
        finished: false,
        ready,
        downloader,
        disk_status: DiskStatus::default(),
    }
}

#[test]
fn reconstructed_setup_does_not_reopen_when_only_clip_is_ready() {
    let setup = external_ffmpeg_setup(DownloadState::NotRequired, DownloadState::Idle, false);

    assert!(setup.ready());
    assert!(!setup.finished);
}

#[test]
fn production_setup_inventory_keeps_optional_audio_and_external_video() {
    let configs = setup_configs();

    assert!(configs.iter().any(
        |config| matches!(config, DownloaderConfig::AiModel(model) if model.name() == wav2vec2::model().name())
    ));
    assert!(
        configs
            .iter()
            .any(|config| matches!(config, DownloaderConfig::Ffmepg))
    );
}

#[test]
fn failed_required_clip_download_remains_in_setup() {
    let mut setup = external_ffmpeg_setup(
        DownloadState::Downloading(DownloadBytes {
            downloaded: 10,
            total: Some(100),
        }),
        DownloadState::Idle,
        true,
    );

    let _ = setup.update(Message::DownloaderMessage(
        downloader_message::Message::AiModelProgressUpdated(
            0,
            DownloadProgress::Errored("checksum mismatch".to_owned()),
        ),
    ));

    assert!(!setup.ready());
    assert!(!setup.finished);
}

#[test]
fn successful_clip_download_completes_setup_without_audio_or_video() {
    let mut setup = external_ffmpeg_setup(
        DownloadState::Downloading(DownloadBytes {
            downloaded: 90,
            total: Some(100),
        }),
        DownloadState::Idle,
        true,
    );

    let _ = setup.update(Message::DownloaderMessage(
        downloader_message::Message::AiModelProgressUpdated(
            0,
            DownloadProgress::Finished(DownloaderConfig::AiModel(clip::model())),
        ),
    ));

    assert!(setup.ready());
    assert!(setup.finished);
}

#[test]
fn ready_clip_with_housekeeping_warning_still_completes_setup() {
    let mut setup = external_ffmpeg_setup(
        DownloadState::Downloading(DownloadBytes {
            downloaded: 90,
            total: Some(100),
        }),
        DownloadState::Idle,
        true,
    );

    let _ = setup.update(Message::DownloaderMessage(
        downloader_message::Message::AiModelProgressUpdated(
            0,
            DownloadProgress::Finished(DownloaderConfig::AiModel(clip::model())),
        ),
    ));

    assert!(setup.ready());
    assert!(setup.finished);
}

#[test]
fn optional_audio_failure_does_not_block_successful_clip_completion() {
    let mut setup = external_ffmpeg_setup(
        DownloadState::Downloading(DownloadBytes {
            downloaded: 90,
            total: Some(100),
        }),
        DownloadState::Errored("optional download failed".to_owned()),
        true,
    );

    let _ = setup.update(Message::DownloaderMessage(
        downloader_message::Message::AiModelProgressUpdated(
            0,
            DownloadProgress::Finished(DownloaderConfig::AiModel(clip::model())),
        ),
    ));

    assert!(setup.ready());
    assert!(setup.finished);
}

#[test]
fn explicit_skip_is_the_only_not_ready_bypass() {
    let mut setup = external_ffmpeg_setup(DownloadState::Idle, DownloadState::Idle, false);

    let _ = setup.update(Message::Skip);

    assert!(!setup.ready());
    assert!(setup.finished);
}

/// T089 (RFC 048 §4) §7: "a `view()` call with no message in between
/// performs no new disk query" - `super::DISK_STATUS_COMPUTE_COUNT`
/// is the counting seam `refresh_disk_status` increments on every
/// real call; `view()` must never touch it.
#[test]
fn repeated_view_calls_perform_no_new_disk_query() {
    let setup = external_ffmpeg_setup(DownloadState::Idle, DownloadState::Idle, false);
    super::DISK_STATUS_COMPUTE_COUNT.with(|c| c.set(0));

    for _ in 0..5 {
        let _ = setup.view();
    }

    assert_eq!(
        super::DISK_STATUS_COMPUTE_COUNT.with(|c| c.get()),
        0,
        "view() must read self.disk_status, never recompute it"
    );
}

/// The other half of the same property: `update()` *does* refresh
/// it, exactly once per message - the named refresh point (any
/// message, including download progress and completion).
#[test]
fn update_refreshes_disk_status_exactly_once_per_message() {
    let mut setup = external_ffmpeg_setup(DownloadState::Idle, DownloadState::Idle, false);
    super::DISK_STATUS_COMPUTE_COUNT.with(|c| c.set(0));

    let _ = setup.update(Message::DownloaderMessage(
        downloader_message::Message::AiModelProgressUpdated(
            0,
            DownloadProgress::Downloading(DownloadBytes {
                downloaded: 1,
                total: Some(100),
            }),
        ),
    ));

    assert_eq!(
        super::DISK_STATUS_COMPUTE_COUNT.with(|c| c.get()),
        1,
        "a download-progress message must refresh disk_status exactly once"
    );
}
