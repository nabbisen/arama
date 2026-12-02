use arama_ai::model::model_container::{ModelContainer, SourceUrl};

use super::{
    Downloader,
    config::DownloaderConfig,
    message::Message,
    refresh_disk_info,
    state::{DownloadBytes, DownloadProgress, DownloadState, DownloaderState},
};

fn test_model_config() -> DownloaderConfig {
    DownloaderConfig::AiModel(
        ModelContainer::new(
            "test-model",
            SourceUrl::ModelSafetensors("https://example.invalid/model".to_owned()),
            "0000000000000000000000000000000000000000000000000000000000000000",
            None,
            1024,
            None,
        )
        .expect("valid test model"),
    )
}

fn downloader_with_states(states: Vec<DownloadState>) -> Downloader {
    Downloader {
        is_downloading: true,
        states: states
            .into_iter()
            .map(|download_state| DownloaderState {
                config: test_model_config(),
                file_size: None,
                download_state,
            })
            .collect(),
        disk_info: refresh_disk_info(),
    }
}

#[test]
fn ai_progress_error_records_error_and_stops_when_all_done() {
    let mut downloader = downloader_with_states(vec![DownloadState::Downloading(DownloadBytes {
        downloaded: 42,
        total: Some(100),
    })]);

    let _ = downloader.update(Message::AiModelProgressUpdated(
        0,
        DownloadProgress::Errored("checksum mismatch".to_owned()),
    ));

    assert_eq!(
        downloader.states[0].download_state,
        DownloadState::Errored("checksum mismatch".to_owned())
    );
    assert!(!downloader.is_downloading);
}

#[test]
fn ai_progress_keeps_downloading_until_every_state_is_done() {
    let mut downloader = downloader_with_states(vec![
        DownloadState::Downloading(DownloadBytes::default()),
        DownloadState::Idle,
    ]);

    let _ = downloader.update(Message::AiModelProgressUpdated(
        0,
        DownloadProgress::Finished(test_model_config()),
    ));

    assert_eq!(downloader.states[0].download_state, DownloadState::Finished);
    assert!(downloader.is_downloading);
}

#[test]
fn start_request_transitions_external_ffmpeg_to_discovery() {
    let mut downloader = Downloader::from_states_for_test(
        vec![(DownloaderConfig::Ffmepg, DownloadState::Idle)],
        false,
    );

    let _ = downloader.update(Message::StartDownloads);

    assert_eq!(downloader.states[0].download_state, DownloadState::Checking);
}

#[test]
fn setup_readiness_is_clip_only_with_external_ffmpeg() {
    let clip = DownloaderConfig::AiModel(arama_ai::model::model_container::clip::model());
    let wav2vec2 = DownloaderConfig::AiModel(arama_ai::model::model_container::wav2vec2::model());
    let downloader = Downloader::from_states_for_test(
        vec![
            (clip, DownloadState::NotRequired),
            (wav2vec2, DownloadState::Idle),
            (DownloaderConfig::Ffmepg, DownloadState::Idle),
        ],
        false,
    );

    assert!(downloader.requirements_ready());
}

/// T089 (RFC 048 §4) §7: `view()` must read `self.disk_info`, never
/// recompute it - `super::DISK_INFO_COMPUTE_COUNT` is the counting
/// seam `refresh_disk_info` increments on every real call.
#[test]
fn repeated_view_calls_perform_no_new_disk_query() {
    let downloader = downloader_with_states(vec![DownloadState::Idle]);
    super::DISK_INFO_COMPUTE_COUNT.with(|c| c.set(0));

    for _ in 0..5 {
        let _ = downloader.view();
    }

    assert_eq!(
        super::DISK_INFO_COMPUTE_COUNT.with(|c| c.get()),
        0,
        "view() must not query disk space itself"
    );
}

/// The other half: `update()` *does* refresh it, exactly once per
/// message - including a download-progress message.
#[test]
fn update_refreshes_disk_info_exactly_once_per_message() {
    let mut downloader = downloader_with_states(vec![DownloadState::Downloading(DownloadBytes {
        downloaded: 10,
        total: Some(100),
    })]);
    super::DISK_INFO_COMPUTE_COUNT.with(|c| c.set(0));

    let _ = downloader.update(Message::AiModelProgressUpdated(
        0,
        DownloadProgress::Downloading(DownloadBytes {
            downloaded: 20,
            total: Some(100),
        }),
    ));

    assert_eq!(
        super::DISK_INFO_COMPUTE_COUNT.with(|c| c.get()),
        1,
        "a download-progress message must refresh disk_info exactly once"
    );
}
