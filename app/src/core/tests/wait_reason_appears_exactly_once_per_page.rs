//! Review 201 R6: the footer belongs to `AppLayout` and renders on
//! every page, not only the Explorer. Review 201 R2 wired the
//! deferred-indexing wait reason into the footer unconditionally, so
//! on the Cache page and on Settings -> General the line rendered
//! TWICE: once in the page's own view (R2's other two sites) and once
//! in the footer - breaking RFC 055 principle 7, "say it once".
//!
//! Fixed in `app/src/core/view.rs` by passing the wait reason to
//! `Footer::view` only when `self.nav_page == NavPage::Explorer`, and
//! `None` otherwise.
//!
//! Review 201 R2's own tests
//! (`pending_indexing_wait_reason_is_shown_where_the_user_acted.rs`)
//! already check that the line is *present* on each of the three
//! pages; they use `Iterator::any`, which cannot distinguish "shown
//! once" from "shown twice". These tests count every occurrence of
//! the exact wait-reason text in the whole rendered tree instead, and
//! assert it is exactly one on every page - the property R2's own
//! tests could not have caught.

use super::*;

/// Common setup: an isolated `App`, past setup, with a deferred
/// indexing request recorded while `Deleting` - the same fixture
/// shape `pending_indexing_wait_reason_is_shown_where_the_user_acted.rs`
/// uses.
fn app_with_deferred_delete(
    label: &str,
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
    app.cache_activity = CacheActivity::Deleting;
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

const WAITING_AFTER_DELETE: &str = "Waiting for the cache to finish being deleted.";

/// Every occurrence of `needle` among the text actually rendered by
/// `app.view()` - not merely whether it occurs at all.
fn count_occurrences(app: &App, needle: &str) -> usize {
    layout_probe::find_all_text_with(
        App::settings(),
        iced::window::Settings::default().size,
        app.view(),
    )
    .into_iter()
    .filter(|target| match target {
        iced_test::selector::Target::Text { content, .. } => content.contains(needle),
        _ => false,
    })
    .count()
}

#[test]
fn cache_page_shows_the_wait_reason_exactly_once() {
    let (mut app, _guard, previous, scratch) = app_with_deferred_delete("r6-cache-page-once");
    app.nav_page = NavPage::Cache;

    assert_eq!(
        count_occurrences(&app, WAITING_AFTER_DELETE),
        1,
        "the Cache page must show the wait reason exactly once - in the page itself, \
         never also duplicated into the footer"
    );

    cleanup(previous, &scratch);
}

#[test]
fn settings_general_shows_the_wait_reason_exactly_once() {
    let (mut app, _guard, previous, scratch) = app_with_deferred_delete("r6-settings-general-once");
    app.nav_page = NavPage::Settings;
    // Tab::General is SettingsDialog's own default - no TabSelect
    // needed to reach it.

    assert_eq!(
        count_occurrences(&app, WAITING_AFTER_DELETE),
        1,
        "Settings -> General must show the wait reason exactly once - under its two \
         controls, never also duplicated into the footer"
    );

    cleanup(previous, &scratch);
}

#[test]
fn explorer_shows_the_wait_reason_exactly_once_in_the_footer() {
    let (mut app, _guard, previous, scratch) = app_with_deferred_delete("r6-explorer-once");
    app.nav_page = NavPage::Explorer;

    assert_eq!(
        count_occurrences(&app, WAITING_AFTER_DELETE),
        1,
        "the Explorer has no status line of its own, so the footer must show the wait \
         reason exactly once - not zero (R2) and not duplicated (not applicable here, \
         since the Explorer has only the footer to show it in, but recorded for symmetry \
         with the other two pages)"
    );

    cleanup(previous, &scratch);
}
