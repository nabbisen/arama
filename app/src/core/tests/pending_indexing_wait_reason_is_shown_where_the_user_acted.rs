//! Review 201 R2: the "Waiting for the cache to finish being
//! deleted/pruned." line used to render only on the Cache page
//! (`pending_indexing_reason` -> `cache_page::view`), even though a
//! deferral can start from the Explorer (a folder chosen while
//! `Deleting`/`Pruning`) or Settings -> General (*Media*/*Sub-folders*
//! changed) - a user acting in either of those two places saw nothing
//! explaining the wait.
//!
//! Fixed by reusing the one source already derived in
//! `app/src/core/view.rs` (`App::pending_indexing_reason`, via the new
//! `pending_indexing_wait_reason()`) at two more render sites: the
//! Explorer's footer (it has no status line of its own, confirmed by
//! search) and Settings -> General, under the two controls
//! (*Media*/*Sub-folders*) that can cause the deferral. These tests
//! assert the line is present while a request is deferred and absent
//! otherwise, for all three places, through the real `App::view()`.

use super::*;

/// Common setup: an isolated `App`, past setup, with a deferred
/// indexing request recorded and `cache_activity` forced to whichever
/// activity (`Deleting`/`Pruning`) the deferral is waiting on.
fn app_with_deferred_request(
    label: &str,
    activity: CacheActivity,
) -> (
    App,
    std::sync::MutexGuard<'static, ()>,
    Option<std::ffi::OsString>,
    PathBuf,
) {
    let guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home(label);
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.cache_activity = activity;
    app.pending_indexing = Some(PendingIndexing::ReuseDirNode);

    (app, guard, previous, scratch)
}

fn cleanup(previous: Option<std::ffi::OsString>, scratch: &PathBuf) {
    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(scratch);
}

fn renders_text(app: &App, needle: &str) -> bool {
    layout_probe::find_all_text_with(
        App::settings(),
        iced::window::Settings::default().size,
        app.view(),
    )
    .into_iter()
    .any(|target| match target {
        iced_test::selector::Target::Text { content, .. } => content.contains(needle),
        _ => false,
    })
}

const WAITING_AFTER_DELETE: &str = "Waiting for the cache to finish being deleted.";

#[test]
fn cache_page_shows_the_wait_reason_while_deferred_and_hides_it_otherwise() {
    let (mut app, _guard, previous, scratch) =
        app_with_deferred_request("r2-cache-page-deferred", CacheActivity::Deleting);
    app.nav_page = NavPage::Cache;

    assert!(
        renders_text(&app, WAITING_AFTER_DELETE),
        "the Cache page must show the wait reason while a request is deferred"
    );

    app.pending_indexing = None;
    assert!(
        !renders_text(&app, WAITING_AFTER_DELETE),
        "the Cache page must not show the wait reason once nothing is deferred"
    );

    cleanup(previous, &scratch);
}

#[test]
fn explorer_footer_shows_the_wait_reason_while_deferred_and_hides_it_otherwise() {
    let (mut app, _guard, previous, scratch) =
        app_with_deferred_request("r2-explorer-footer-deferred", CacheActivity::Pruning);
    app.nav_page = NavPage::Explorer;

    assert!(
        renders_text(&app, "Waiting for the cache to finish being pruned."),
        "the Explorer (via its footer, which has no status line of its own) must show \
         the wait reason while a request is deferred"
    );

    app.pending_indexing = None;
    assert!(
        !renders_text(&app, "Waiting for the cache to finish being pruned."),
        "the Explorer's footer must not show the wait reason once nothing is deferred"
    );

    cleanup(previous, &scratch);
}

#[test]
fn settings_general_tab_shows_the_wait_reason_while_deferred_and_hides_it_otherwise() {
    let (mut app, _guard, previous, scratch) =
        app_with_deferred_request("r2-settings-general-deferred", CacheActivity::Deleting);
    app.nav_page = NavPage::Settings;
    // Tab::General is SettingsDialog's own default - no TabSelect
    // needed to reach it.

    assert!(
        renders_text(&app, WAITING_AFTER_DELETE),
        "Settings -> General must show the wait reason, under the Media/Sub-folders \
         controls that can cause the deferral, while a request is deferred"
    );

    app.pending_indexing = None;
    assert!(
        !renders_text(&app, WAITING_AFTER_DELETE),
        "Settings -> General must not show the wait reason once nothing is deferred"
    );

    cleanup(previous, &scratch);
}

/// R2's own "one source" requirement: the Cache page, the Explorer's
/// footer and Settings -> General must never disagree about whether a
/// request is deferred, because all three read the exact same
/// `pending_indexing_wait_reason()` call - never a second, independent
/// derivation. Checked here by toggling `cache_activity` itself
/// (`Idle`, with nothing deferred) and confirming every location
/// agrees nothing is shown.
#[test]
fn all_three_locations_agree_when_idle_and_nothing_is_deferred() {
    let (mut app, _guard, previous, scratch) =
        app_with_deferred_request("r2-all-three-agree-idle", CacheActivity::Deleting);
    app.cache_activity = CacheActivity::Idle;
    app.pending_indexing = None;

    for page in [NavPage::Explorer, NavPage::Cache, NavPage::Settings] {
        app.nav_page = page.clone();
        assert!(
            !renders_text(&app, WAITING_AFTER_DELETE)
                && !renders_text(&app, "Waiting for the cache to finish being pruned."),
            "{page:?}: nothing is deferred, so no wait reason must render anywhere"
        );
    }

    cleanup(previous, &scratch);
}
