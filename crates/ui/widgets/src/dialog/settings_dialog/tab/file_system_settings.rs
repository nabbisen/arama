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
mod tests {
    use std::sync::Mutex;

    use super::{FS_INFO_COMPUTE_COUNT, FileSystemSettings};

    // This crate has no existing `ARAMA_DATA_HOME`-mutating test to share
    // a lock with (confirmed by search) - this one, local to this file,
    // is enough to keep it from racing a future one added here.
    static DATA_HOME_TEST_LOCK: Mutex<()> = Mutex::new(());

    /// T089 (RFC 048 §4) §7: `view()` must read stored state, never
    /// recompute it.
    #[test]
    fn repeated_view_calls_perform_no_new_disk_query() {
        let settings = FileSystemSettings::new();
        FS_INFO_COMPUTE_COUNT.with(|c| c.set(0));

        for _ in 0..5 {
            let _ = settings.view();
        }

        assert_eq!(
            FS_INFO_COMPUTE_COUNT.with(|c| c.get()),
            0,
            "view() must not query disk space or the cache directory itself"
        );
    }

    /// `refresh()` is the only thing that recomputes it, exactly once
    /// per call - and it is a real recomputation, not a no-op: deleting
    /// the isolated cache directory between two `refresh()` calls must
    /// flip `cache_exists` from true to false.
    #[test]
    fn refresh_recomputes_once_and_reflects_the_real_cache_directory() {
        let _guard = DATA_HOME_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
        let data_home = std::env::temp_dir().join(format!(
            "arama-t089-fs-settings-refresh-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&data_home);
        unsafe {
            std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &data_home);
        }

        let mut settings = FileSystemSettings::new();
        let cache_dir = arama_env::cache_dir().expect("resolves under the isolated data home");
        std::fs::create_dir_all(&cache_dir).unwrap();

        FS_INFO_COMPUTE_COUNT.with(|c| c.set(0));
        settings.refresh();
        assert_eq!(FS_INFO_COMPUTE_COUNT.with(|c| c.get()), 1);
        assert!(
            settings.cache_exists,
            "refresh() must see the cache directory that really exists"
        );

        std::fs::remove_dir_all(&cache_dir).unwrap();
        settings.refresh();
        assert!(
            !settings.cache_exists,
            "refresh() must see that the cache directory is now gone"
        );

        unsafe {
            match &previous {
                Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
                None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
            }
        }
        let _ = std::fs::remove_dir_all(&data_home);
    }
}
