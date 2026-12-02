//! T100 (RFC 055 §6 Q5): "Cache delete"'s own enablement/reason logic,
//! for every `CacheActivityBlocker` value plus the no-blocker (`Idle`)
//! case - in its own file per the project's "never an inline `#[test]`
//! module" rule (T092).
//!
//! Constructed directly (`FileSystemSettings { .. }`) rather than
//! through `FileSystemSettings::new()`/`refresh()`, which both touch
//! the real filesystem (`arama_env::local_dir()`/`cache_dir()`) - the
//! enablement/reason logic itself needs no disk at all, only
//! `cache_exists` and the blocker, so this avoids the ARAMA_DATA_HOME
//! isolation dance entirely.

use super::{CacheActivityBlocker, FileSystemSettings, FsInfo, cache_delete_disabled_reason};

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
