pub mod message;
mod update;
mod view;

use arama_env::{cache_dir, local_dir};
use arama_i18n::t;
use disk_space::DiskSpace;

/// T089 (RFC 048 §4): owned, not borrowed - `view()` used to call
/// `DiskSpace::new` and `cache_dir().is_ok_and(|p| p.exists())` directly
/// on every redraw. Both are refreshed by `refresh()`, called when this
/// tab is selected and after a cache delete completes
/// (`settings_dialog`'s own `update.rs`), never from inside `view()`.
#[derive(Clone, Debug)]
pub struct FileSystemSettings {
    fs_info: FsInfo,
    cache_exists: bool,
}

#[derive(Clone, Debug)]
enum FsInfo {
    Ready { available_gb: f64, total_gb: f64 },
    Unavailable { error: String },
}

// T089 §7: counting test seam, kept `cfg(test)` - see
// `views::setup::DISK_STATUS_COMPUTE_COUNT` for why this is a
// `thread_local`, not a shared `static`.
#[cfg(test)]
thread_local! {
    pub(crate) static FS_INFO_COMPUTE_COUNT: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

fn refresh_fs_info() -> (FsInfo, bool) {
    #[cfg(test)]
    FS_INFO_COMPUTE_COUNT.with(|c| c.set(c.get() + 1));

    let path = local_dir().unwrap_or_else(|_| ".".into());
    let fs_info = match DiskSpace::new(&path) {
        Ok(disk_space) => {
            let disk_space = disk_space.as_gb();
            FsInfo::Ready {
                available_gb: disk_space.available,
                total_gb: disk_space.total,
            }
        }
        Err(err) => FsInfo::Unavailable {
            error: format!("{}: {err}", t("settings.fs.disk_unavailable")),
        },
    };
    let cache_exists = cache_dir().is_ok_and(|path| path.exists());
    (fs_info, cache_exists)
}

impl Default for FileSystemSettings {
    fn default() -> Self {
        Self::new()
    }
}

impl FileSystemSettings {
    /// T086 (RFC 054 §3.3): the Confirm dialog this opens returns focus
    /// here when it closes.
    pub const CACHE_DELETE_BUTTON_ID: &'static str = "file-system-settings-cache-delete-button";

    pub fn new() -> Self {
        let (fs_info, cache_exists) = refresh_fs_info();
        Self {
            fs_info,
            cache_exists,
        }
    }

    pub fn refresh(&mut self) {
        let (fs_info, cache_exists) = refresh_fs_info();
        self.fs_info = fs_info;
        self.cache_exists = cache_exists;
    }

    /// Whether the "Cache delete" button is enabled right now - exactly
    /// the condition `view()` uses for its `on_press_maybe` (review 191).
    /// A read-only accessor so a caller can confirm the button's real
    /// state follows a refresh, without reaching into a private field
    /// across the crate boundary.
    pub fn cache_delete_enabled(&self) -> bool {
        self.cache_exists
    }
}

#[cfg(test)]
mod tests;
