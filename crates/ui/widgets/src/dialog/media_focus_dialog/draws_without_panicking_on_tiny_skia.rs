//! T110 (handoff §7, §9, §15): "on the software renderer, nothing
//! panics" - the media viewer's main image, opened on a missing file
//! and on a video path, its load task actually run (not a
//! hand-constructed `Preview`), drawn through the real headless
//! renderer (`crate::test_support::draws_without_panicking`, which
//! does a real `draw()` pass, not only `layout()` - see its own doc
//! comment for why that distinction matters here: iced #3554 item 2's
//! panic is a *draw*-time one). Also the sentence each case must show
//! (handoff §9: "every unavailable case has its own sentence in the
//! media viewer"), and one real, decodable image so the `from_rgba`
//! path (`Preview::Shown`) is drawn too, not only the two text-only
//! cases - across both the main image and the strip at once, since
//! `dialog.view()` draws both from the one `default_task()` run below.
//!
//! `ARAMA_DATA_HOME` isolated the same way `history_focus.rs` already
//! does in this module, since `default_task()`'s own `similar_media()`
//! half genuinely reads the cache - unrelated to what this file is
//! testing, but still real I/O that must never reach outside a
//! scratch directory.

use std::path::PathBuf;

use arama_env::cache_lookup_strategy::CacheLookupStrategy;

use crate::test_support::{
    DATA_HOME_TEST_LOCK, collect_text, draws_without_panicking, run_task_for_test,
    scratch_data_home,
};

use super::MediaFocusDialog;

/// Runs `dialog`'s real `default_task()` to completion and applies
/// every message it produces to `dialog.update(..)` - the "its load
/// task run" half of each case below, through the same path
/// production code uses (`app::update::component::handle_gallery_
/// message`'s own `ImageSelect` arm), not a hand-built `Preview`.
fn open_and_settle(dialog: &mut MediaFocusDialog) {
    for message in run_task_for_test(dialog.default_task()) {
        let _ = dialog.update(message);
    }
}

fn dialog_for(path: &str) -> MediaFocusDialog {
    MediaFocusDialog::new(
        PathBuf::from(path),
        CacheLookupStrategy::default(),
        0.5,
        None,
        1.0,
    )
}

#[test]
fn a_missing_file_draws_without_panicking_and_says_so() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("media-focus-missing-draws");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut dialog = dialog_for("/nonexistent-t110-fixture.png");
    open_and_settle(&mut dialog);

    draws_without_panicking(dialog.view());
    let texts = collect_text(dialog.view());
    assert!(
        texts.iter().any(|text| text.contains("can't be found")),
        "a missing file's own sentence must be on screen - rendered texts: {texts:?}"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn a_video_path_draws_without_panicking_and_says_so() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("media-focus-video-draws");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    // `decode()` reports `Video` from the extension alone, without
    // opening the file (`decode::tests::a_video_extension_reports_
    // video_without_opening_the_file`) - this path need not exist.
    let mut dialog = dialog_for("/nonexistent-t110-fixture.mp4");
    open_and_settle(&mut dialog);

    draws_without_panicking(dialog.view());
    let texts = collect_text(dialog.view());
    assert!(
        texts
            .iter()
            .any(|text| text.contains("Videos aren't played here")),
        "a video path's own sentence must be on screen - rendered texts: {texts:?}"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Handoff §7's last bullet: "one real decodable image shown in each,
/// so the `from_rgba` path is drawn too" - the main image's own
/// `Preview::Shown` case, through the real decode path (not a
/// hand-built `Decoded`), the same real PNG fixture `app/src/core/
/// tests/gallery_current_item_scroll.rs` already uses for the same
/// reason in the gallery.
#[test]
fn a_real_decodable_image_draws_without_panicking() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("media-focus-real-image-draws");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let real_png = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../packaging/icons/hicolor/32x32/io.github.nabbisen.arama.png"
    );
    let mut dialog = dialog_for(real_png);
    open_and_settle(&mut dialog);

    // Private-field access, legal from this descendant module (same
    // reasoning `update/tests.rs` already relies on elsewhere in this
    // crate) - confirms this test's own premise: the fixture must
    // actually decode, or this would not be exercising the from_rgba
    // path at all.
    assert!(
        matches!(
            dialog.preview_store.preview(std::path::Path::new(real_png)),
            crate::media_preview::Preview::Shown(_)
        ),
        "this test's own premise: the fixture must actually decode, or this is not exercising \
         the from_rgba path at all"
    );
    draws_without_panicking(dialog.view());

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
