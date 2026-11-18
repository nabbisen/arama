pub mod message;
mod update;
pub mod util;
mod view;

use std::io::Result;

use arama_env::MIN_SETUP_DISKSPACE_MB;
use arama_i18n::{t, t_with};
use disk_space::DiskSpace;

use crate::components::setup::downloader::{Downloader, config::DownloaderConfig};
use arama_ai::model::model_container::{clip, wav2vec2};

pub struct Setup {
    pub finished: bool,
    ready: bool,
    downloader: Downloader,
    disk_status: DiskStatus,
}

/// T089 (RFC 048 §4): owned, not borrowed - `view()` used to call
/// `DiskSpace::new` (a `statvfs`/`GetDiskFreeSpaceEx` syscall) directly,
/// on every redraw of the screen that animates download progress. This
/// is computed once (`refresh_disk_status`) at construction and again on
/// every message `Setup::update` handles, so a redraw with no new
/// message between it and the last one performs no new disk query.
#[derive(Clone, Debug, Default)]
struct DiskStatus {
    can_download: bool,
    message: Option<String>,
}

// T089 §7: a counting test seam, kept `cfg(test)` - `thread_local`
// rather than a shared `static`, so that two tests running
// concurrently on different threads (the normal case for this crate's
// test binary) can never see each other's increments; only code
// actually running on the thread executing one particular test can
// touch that test's own count.
#[cfg(test)]
thread_local! {
    pub(crate) static DISK_STATUS_COMPUTE_COUNT: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

fn refresh_disk_status() -> DiskStatus {
    #[cfg(test)]
    DISK_STATUS_COMPUTE_COUNT.with(|c| c.set(c.get() + 1));

    let local_dir = match arama_env::local_dir() {
        Ok(local_dir) => local_dir,
        Err(err) => {
            return DiskStatus {
                can_download: false,
                message: Some(format!("{}: {}", t("setup.status.error"), err)),
            };
        }
    };

    let disk_space = match DiskSpace::new(&local_dir) {
        Ok(disk_space) => disk_space,
        Err(err) => {
            return DiskStatus {
                can_download: false,
                message: Some(format!("{}: {}", t("setup.status.error"), err)),
            };
        }
    };

    let disk_space_ok = (MIN_SETUP_DISKSPACE_MB as f64) < disk_space.as_mb().available;
    DiskStatus {
        can_download: disk_space_ok,
        message: (!disk_space_ok).then(|| {
            t_with(
                "setup.no_space",
                &[("{mb}", &MIN_SETUP_DISKSPACE_MB.to_string())],
            )
        }),
    }
}

impl Setup {
    /// Create a fallback Setup that reports itself as already finished,
    /// bypassing the setup wizard. Used when `Setup::default()` fails.
    pub fn fallback() -> Self {
        Self {
            finished: true,
            ready: true,
            downloader: Downloader::new(vec![]),
            disk_status: refresh_disk_status(),
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn default() -> Result<Self> {
        let downloader = Downloader::new(setup_configs());
        let ready = downloader.requirements_ready();
        Ok(Self {
            finished: false,
            ready,
            downloader,
            disk_status: refresh_disk_status(),
        })
    }

    pub fn initial_task(&self) -> iced::Task<message::Message> {
        self.downloader
            .initial_task()
            .map(message::Message::DownloaderMessage)
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    pub fn set_ffmpeg_ready(&mut self, ready: bool) {
        self.downloader.set_external_ffmpeg_ready(ready);
    }

    pub fn set_ffmpeg_checking(&mut self) {
        self.downloader.set_external_ffmpeg_checking();
    }

    pub fn set_ffmpeg_draining(&mut self) {
        self.downloader.set_external_ffmpeg_draining();
    }
}

fn setup_configs() -> Vec<DownloaderConfig> {
    vec![
        DownloaderConfig::AiModel(clip::model()),
        DownloaderConfig::AiModel(wav2vec2::model()),
        DownloaderConfig::Ffmepg,
    ]
}

#[cfg(test)]
mod tests {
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
                    DownloaderConfig::AiModel(model)
                        if model.name() == wav2vec2::model().name() =>
                    {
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
}
