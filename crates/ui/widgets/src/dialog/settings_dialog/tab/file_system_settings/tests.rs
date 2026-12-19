use super::{
    CacheActivityBlocker, FS_INFO_COMPUTE_COUNT, FileSystemSettings, FsInfo,
    cache_delete_disabled_reason,
};

// T105 rework (review 206 R2/R6): this used to be a `Mutex` local to
// this file, with a comment noting there was no other `ARAMA_DATA_HOME`
// -mutating test in this crate to share it with (confirmed by search,
// at the time). That stopped being true once the media-focus-dialog
// history test needed the same isolation - a second, separate `Mutex`
// here would not have blocked that one, letting both race the same
// process-global environment variable. Shared now, in `test_support`.
use crate::test_support::DATA_HOME_TEST_LOCK;

/// T100 (RFC 055 §6 Q5): constructed directly (`FileSystemSettings {
/// .. }`) rather than through `FileSystemSettings::new()`/`refresh()`,
/// which both touch the real filesystem
/// (`arama_env::local_dir()`/`cache_dir()`) - the enablement/reason
/// logic below needs no disk at all, only `cache_exists` and the
/// blocker, so this avoids the `ARAMA_DATA_HOME` isolation dance
/// entirely.
fn settings(cache_exists: bool) -> FileSystemSettings {
    FileSystemSettings {
        fs_info: FsInfo::Ready {
            available_gb: 1.0,
            total_gb: 2.0,
        },
        cache_exists,
    }
}

/// §6.2: enabled only when the cache exists *and* nothing else is
/// running (`blocker` is `None` exactly when `CacheActivity::Idle`).
#[test]
fn cache_delete_enabled_requires_both_cache_exists_and_idle() {
    let present = settings(true);
    let absent = settings(false);

    assert!(present.cache_delete_enabled(None), "cache exists, idle");
    assert!(
        !absent.cache_delete_enabled(None),
        "idle, but no cache to delete"
    );

    for blocker in [
        CacheActivityBlocker::Indexing,
        CacheActivityBlocker::Pruning,
        CacheActivityBlocker::Deleting,
    ] {
        assert!(
            !present.cache_delete_enabled(Some(blocker)),
            "{blocker:?} must disable Cache delete even though the cache exists"
        );
        assert!(
            !absent.cache_delete_enabled(Some(blocker)),
            "{blocker:?} and no cache: still disabled"
        );
    }
}

/// §6.5: the reason line under the disabled button - present for
/// `Indexing`/`Pruning`, absent for `Deleting` (self-evident: the
/// button that was just pressed is what put it there) and for `Idle`.
#[test]
fn cache_delete_disabled_reason_matches_the_spec_wording() {
    assert_eq!(cache_delete_disabled_reason(None), None);
    assert_eq!(
        cache_delete_disabled_reason(Some(CacheActivityBlocker::Deleting)),
        None
    );

    let indexing = cache_delete_disabled_reason(Some(CacheActivityBlocker::Indexing))
        .expect("Indexing must give a reason");
    assert_eq!(
        indexing,
        "Indexing is running. Stop it, or wait for it to finish, to delete the cache."
    );

    let pruning = cache_delete_disabled_reason(Some(CacheActivityBlocker::Pruning))
        .expect("Pruning must give a reason");
    assert_eq!(pruning, "Pruning is running.");
}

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
