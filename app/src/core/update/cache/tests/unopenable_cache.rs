use std::sync::{Arc, atomic::AtomicBool};

use arama_env::DATA_HOME_ENV_VAR;
use arama_i18n::t;

use crate::core::update::cache::run_thumbnail_phase;
use crate::core::{ARAMA_DATA_HOME_TEST_LOCK, App, CacheActivity, message::Message};

use super::thumbnail_phase_fixture;

/// T069: a cache that cannot be opened must tell the user, not
/// quietly produce the same empty `vec![]` as "nothing to index."
/// Forces the realistic review-159 shape (a schema/format this
/// build's `ImageCacheWriter` refuses) the simplest reliable way: a
/// *directory* sitting where the cache file itself must be, which no
/// SQLite engine can open as a database on any platform.
#[test]
fn an_unopenable_cache_tells_the_user_instead_of_claiming_nothing_to_index() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(DATA_HOME_ENV_VAR);
    let (data_home, source_dir, dir_node) = thumbnail_phase_fixture("unopenable-cache", 3);
    unsafe {
        std::env::set_var(DATA_HOME_ENV_VAR, &data_home);
    }

    let cache_path =
        arama_env::cache_storage_path().expect("resolves under the isolated data home");
    std::fs::create_dir_all(&cache_path).expect("stage a directory where the cache file must be");

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let result = runtime.block_on(run_thumbnail_phase(dir_node, cancel_flag));

    let err = result.expect_err("a directory in place of the cache file must not open");
    assert!(
        err.contains(&t("toast.indexing_unavailable.writer.body")),
        "the error must name which open failed, not just that something did: {err}"
    );

    let mut app = App::new().0;
    // Review 201 R1: `ThumbnailCacheFinished` now carries a run
    // identity, checked against `cache_activity` before this handler
    // does anything - realistically, this completion only ever
    // arrives while actually indexing, so set that up directly rather
    // than relying on whatever this isolated data home's own
    // startup/setup state happened to resolve `cache_activity` to.
    app.cache_activity = CacheActivity::Indexing {
        path: source_dir.clone(),
        run: 0,
    };
    let _ = app.update(Message::ThumbnailCacheFinished(Err(err), 0));
    assert!(
        app.toasts
            .iter()
            .any(|toast| toast.title == t("toast.indexing_unavailable.title")),
        "the user must be told the cache could not be opened, not left with silence \
         (toasts: {:?})",
        app.toasts.iter().map(|t| &t.title).collect::<Vec<_>>()
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&data_home);
    let _ = std::fs::remove_dir_all(&source_dir);
}
