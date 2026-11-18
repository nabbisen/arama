pub mod config;
pub mod message;
pub mod state;
mod update;
mod view;

use arama_env::local_dir;
use disk_space::DiskSpace;

use config::DownloaderConfig;
use state::{DownloadState, DownloaderState};

#[derive(Debug, Clone)]
pub struct Downloader {
    pub is_downloading: bool,
    states: Vec<DownloaderState>,
    disk_info: DiskInfo,
}

/// T089 (RFC 048 §4): owned, not borrowed - `view()` used to call
/// `DiskSpace::new` directly on every redraw of the download-progress
/// screen. Computed once at construction and refreshed at the end of
/// every `update()` call (every download-progress and completion
/// message passes through there), so a redraw between messages performs
/// no new disk query. Mirrors the three outcomes `disk_info_view()` used
/// to branch on.
#[derive(Debug, Clone)]
enum DiskInfo {
    Ready {
        local_dir: String,
        available_gb: f64,
        total_gb: f64,
    },
    LocalDirError {
        error: String,
    },
    DiskSpaceError {
        local_dir: String,
        error: String,
    },
}

// T089 §7: counting test seam, kept `cfg(test)` - see
// `views::setup::DISK_STATUS_COMPUTE_COUNT` for why this is a
// `thread_local`, not a shared `static`.
#[cfg(test)]
thread_local! {
    pub(crate) static DISK_INFO_COMPUTE_COUNT: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

fn refresh_disk_info() -> DiskInfo {
    #[cfg(test)]
    DISK_INFO_COMPUTE_COUNT.with(|c| c.set(c.get() + 1));

    let local_dir = match local_dir() {
        Ok(local_dir) => local_dir,
        Err(err) => {
            return DiskInfo::LocalDirError {
                error: err.to_string(),
            };
        }
    };

    let disk_space = match DiskSpace::new(&local_dir) {
        Ok(disk_space) => disk_space,
        Err(err) => {
            return DiskInfo::DiskSpaceError {
                local_dir: local_dir.to_string_lossy().to_string(),
                error: err.to_string(),
            };
        }
    };

    let disk_space_as_gb = disk_space.as_gb();
    DiskInfo::Ready {
        local_dir: local_dir.to_string_lossy().to_string(),
        available_gb: disk_space_as_gb.available,
        total_gb: disk_space_as_gb.total,
    }
}

impl Downloader {
    pub fn new(configs: Vec<DownloaderConfig>) -> Self {
        let states = configs
            .into_iter()
            .map(|config| {
                let download_state = match &config {
                    DownloaderConfig::AiModel(model_container) => {
                        if model_container.clone().ready().unwrap_or(false) {
                            DownloadState::NotRequired
                        } else {
                            DownloadState::default()
                        }
                    }
                    DownloaderConfig::Ffmepg => DownloadState::ExternalRequired,
                };

                DownloaderState {
                    config,
                    file_size: None,
                    download_state,
                }
            })
            .collect();

        Self {
            is_downloading: false,
            states,
            disk_info: refresh_disk_info(),
        }
    }

    pub fn initial_task(&self) -> iced::Task<message::Message> {
        iced::Task::done(message::Message::CheckResources)
    }

    pub fn requirements_ready(&self) -> bool {
        let ready = |state: &DownloaderState| {
            matches!(
                state.download_state,
                DownloadState::Finished | DownloadState::NotRequired
            )
        };

        let named_model_ready = |name: &str| {
            self.states.iter().any(|state| {
                matches!(&state.config, DownloaderConfig::AiModel(model) if model.name() == name)
                    && ready(state)
            })
        };
        crate::views::setup::util::resources_ready(named_model_ready(
            arama_ai::model::model_container::clip::model().name(),
        ))
    }

    pub fn can_start_downloads(&self) -> bool {
        !self
            .states
            .iter()
            .any(|state| state.download_state == DownloadState::Checking)
    }

    pub fn set_external_ffmpeg_ready(&mut self, ready: bool) {
        if let Some(state) = self
            .states
            .iter_mut()
            .find(|state| matches!(state.config, DownloaderConfig::Ffmepg))
        {
            state.file_size = None;
            state.download_state = if ready {
                DownloadState::NotRequired
            } else {
                DownloadState::ExternalRequired
            };
        }
    }

    pub fn set_external_ffmpeg_checking(&mut self) {
        if let Some(state) = self
            .states
            .iter_mut()
            .find(|state| matches!(state.config, DownloaderConfig::Ffmepg))
        {
            state.download_state = DownloadState::Checking;
        }
    }

    pub fn set_external_ffmpeg_draining(&mut self) {
        if let Some(state) = self
            .states
            .iter_mut()
            .find(|state| matches!(state.config, DownloaderConfig::Ffmepg))
        {
            state.download_state = DownloadState::WorkerDraining;
        }
    }

    #[cfg(test)]
    pub(crate) fn from_states_for_test(
        states: Vec<(DownloaderConfig, DownloadState)>,
        is_downloading: bool,
    ) -> Self {
        Self {
            is_downloading,
            states: states
                .into_iter()
                .map(|(config, download_state)| DownloaderState {
                    config,
                    file_size: None,
                    download_state,
                })
                .collect(),
            disk_info: refresh_disk_info(),
        }
    }
}

#[cfg(test)]
mod tests {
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
        let mut downloader =
            downloader_with_states(vec![DownloadState::Downloading(DownloadBytes {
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
        let wav2vec2 =
            DownloaderConfig::AiModel(arama_ai::model::model_container::wav2vec2::model());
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
        let mut downloader =
            downloader_with_states(vec![DownloadState::Downloading(DownloadBytes {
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
}
