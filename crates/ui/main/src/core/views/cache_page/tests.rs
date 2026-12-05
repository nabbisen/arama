//! T100 (RFC 055 §6 Q5): "Cache this dir" and Prune's own enablement
//! logic, for every state `CachePage::view` can be given - in its own
//! file per the project's "never an inline `#[test]` module" rule
//! (T092). No disk I/O: `CachePage::default()` touches nothing, unlike
//! `load_task()`/`run_started()`'s own callers. A descendant of
//! `cache_page`, so it can set the page's own private fields directly
//! instead of inventing test-only setters.

use std::path::PathBuf;

use super::CachePage;

fn path() -> PathBuf {
    PathBuf::from("/tmp/t100-cache-page-activity")
}

/// §6.2: "Cache this dir" stays enabled during `Idle` or `Indexing`
/// (replaces the run in flight) - only `Pruning`/`Deleting` disable it.
/// `idle`/`indexing_path` are the two values that fully describe those
/// four states for this one control (there is no fifth "Pruning or
/// Deleting" bit to pass separately - `!idle && indexing_path.is_none()`
/// already means exactly that).
#[test]
fn cache_this_dir_enabled_follows_the_spec_for_every_activity() {
    // Idle: idle=true, no indexing path.
    assert!(CachePage::cache_this_dir_enabled(true, None));
    // Indexing: not idle, but an indexing path is set - the replace case.
    assert!(CachePage::cache_this_dir_enabled(
        false,
        Some(path().as_path())
    ));
    // Pruning or Deleting: not idle, and nothing is indexing either.
    assert!(!CachePage::cache_this_dir_enabled(false, None));
}

/// §6.2: Prune is enabled only when `Idle` *and* its one-off byte
/// target parses - every other activity disables it outright, even
/// with a valid target typed in.
#[test]
fn prune_enabled_requires_idle_and_a_valid_target() {
    let mut page = CachePage::default();
    assert!(
        !page.prune_enabled(true),
        "empty target input must not enable Prune even while idle"
    );

    page.prune_target_input = "512".to_owned();
    assert!(
        page.prune_enabled(true),
        "idle with a valid target must enable Prune"
    );
    assert!(
        !page.prune_enabled(false),
        "Indexing/Pruning/Deleting (anything not idle) must disable Prune \
         even with the same valid target"
    );
}

/// handoff §2's actual bug: `App::cache_activity` becoming `Indexing`
/// is necessary but not sufficient - the Cache page's own ⏳ row only
/// appears once `run_started` is actually called. This is the seam the
/// Settings-start regression test (`t100_settings_triggered_indexing.rs`,
/// in the `app` crate) checks against, confirmed directly here.
#[test]
fn run_started_inserts_a_placeholder_row_has_row_for_finds_it() {
    let mut page = CachePage::default();
    let dir = path();
    let key = dir
        .canonicalize()
        .unwrap_or_else(|_| dir.clone())
        .to_string_lossy()
        .into_owned();

    assert!(!page.has_row_for(&key), "nothing cached yet");
    page.run_started(dir);
    assert!(
        page.has_row_for(&key),
        "run_started must insert a placeholder row for the directory it starts"
    );
}
