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

/// T100 (RFC 055 §6 Q5): whichever cache activity is blocking *Cache
/// delete* right now, if any - supplied by the caller (`App`) every
/// frame, derived from its one `CacheActivity` state (handoff §11);
/// this tab never stores it. Drives both the button's own enablement
/// and the reason line shown under it while disabled (handoff §6.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheActivityBlocker {
    Indexing,
    Pruning,
    /// *Cache delete* is always disabled while a delete is already in
    /// progress too, but that case needs no reason line of its own
    /// (handoff §6.5 gives wording only for `Indexing`/`Pruning`) - the
    /// button being mid-click in the only screen that could show this
    /// makes the reason self-evident.
    Deleting,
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
    ///
    /// T100 (handoff §6.2): enabled only when the cache exists *and*
    /// nothing else is running - `blocker` is `None` exactly when
    /// `App::CacheActivity::Idle`.
    pub fn cache_delete_enabled(&self, blocker: Option<CacheActivityBlocker>) -> bool {
        self.cache_exists && blocker.is_none()
    }
}

/// T100 (handoff §6.5): the reason shown under the disabled *Cache
/// delete* button - `None` when it is disabled only because the cache
/// does not exist (unchanged from before this task), or while a delete
/// is already in progress (`CacheActivityBlocker::Deleting`'s own
/// comment).
pub fn cache_delete_disabled_reason(blocker: Option<CacheActivityBlocker>) -> Option<String> {
    match blocker {
        Some(CacheActivityBlocker::Indexing) => {
            Some(t("settings.fs.cache_delete_disabled.indexing"))
        }
        Some(CacheActivityBlocker::Pruning) => Some(t("settings.fs.cache_delete_disabled.pruning")),
        Some(CacheActivityBlocker::Deleting) | None => None,
    }
}

#[cfg(test)]
#[path = "file_system_settings/t100_cache_activity_tests.rs"]
mod t100_cache_activity_tests;

#[cfg(test)]
mod tests;
