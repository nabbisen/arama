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
        let _ = settings.view(None);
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
