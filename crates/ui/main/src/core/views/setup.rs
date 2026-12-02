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
mod tests;
