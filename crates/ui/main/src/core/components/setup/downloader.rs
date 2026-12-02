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
mod tests;
