//! T100 (handoff §2/§6.3/§7): the regression test for the handoff's own
//! named bug - `TargetMediaTypeChanged`/`SubDirDepthLimitChanged` used
//! to call `processing_on()` directly, never `cache_page.run_started`,
//! so the Cache page's own placeholder row never appeared for a
//! Settings-triggered run even though the aside correctly showed it as
//! busy.
//!
//! The structural equivalent in the new single-`CacheActivity`
//! architecture is: moving `cache_activity` to `Indexing` without also
//! calling `run_started` (`cache_page::has_row_for` is the seam this
//! checks, confirmed directly against `CachePage` itself in
//! `crates/ui/main/src/core/views/cache_page/t100_cache_activity_tests.rs::
//! run_started_inserts_a_placeholder_row_has_row_for_finds_it`).
//!
//! §7 requires this test to be shown failing against the bug and
//! passing against the fix - done by hand, not encoded here: see the
//! T100 review-request package's evidence section for the exact
//! before/after `cargo test` transcripts (the fix was briefly reverted
//! to the bug-equivalent form, this test run to see it fail on the
//! `has_row_for` assertion below, then the fix restored and the test
//! re-run to see it pass - both against this exact test, unchanged).

use super::*;

#[test]
fn target_media_type_changed_starts_a_real_run_cache_page_gets_its_placeholder_row() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("settings-start-has-row-for");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    // Known precondition, independent of whatever this isolated data
    // home's own setup/startup state happens to resolve to (the same
    // reasoning as the sibling test in `tests.rs` this one was split
    // out of, review 161 #1's neighbour).
    app.cache_activity = CacheActivity::Idle;
    let root_dir_path = app.settings.root_dir_path.clone();
    let row_key = std::path::PathBuf::from(&root_dir_path)
        .canonicalize()
        .unwrap_or_else(|_| std::path::PathBuf::from(&root_dir_path))
        .to_string_lossy()
        .into_owned();

    assert!(
        !app.cache_page.has_row_for(&row_key),
        "nothing has been cached yet"
    );

    let _ = app.update(Message::SettingsDialogMessage(
        arama_ui_widgets::dialog::settings_dialog::message::Message::TargetMediaTypeChanged(
            arama_env::target_media_type::TargetMediaType {
                include_image: true,
                include_video: true,
            },
        ),
    ));

    assert_eq!(
        app.cache_activity,
        CacheActivity::Indexing {
            path: std::path::PathBuf::from(&root_dir_path)
        },
        "a Settings change that affects indexing must start a real run"
    );
    assert!(
        app.cache_page.has_row_for(&row_key),
        "the handoff's own bug: cache_activity moved to Indexing, but the \
         Cache page's own placeholder row never appeared, because the old \
         code never called `run_started` - this is the exact seam §2 \
         names"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
