//! T110 (review 209 round 4, R17; review 209 round 5 dispatch item 2):
//! `handle_nav_to` (`app/src/core/update/ui.rs`) clears the gallery's
//! own `Visibility` sets the moment the user leaves Explorer, since no
//! sensor can ever fire an `on_hide` for a tree that is not drawn at
//! all while the user is on Cache or Settings - review 209 round 4's
//! own R17 finding ("coming back to the Explorer page after indexing
//! finished while on Cache/Settings leaves the gallery blank"). That
//! hook has only ever been exercised by hand so far (reading the
//! source); this is its first automated test, against a real `App`.

use super::*;
use arama_ui_main::views::gallery;

fn thumbnail() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../packaging/icons/hicolor/32x32/io.github.nabbisen.arama.png"
    )
    .to_owned()
}

fn one_file_folder(
    dir: std::path::PathBuf,
) -> std::collections::BTreeMap<std::path::PathBuf, std::collections::BTreeMap<String, String>> {
    let mut inner = std::collections::BTreeMap::new();
    inner.insert("only".to_owned(), thumbnail());
    let mut outer = std::collections::BTreeMap::new();
    outer.insert(dir, inner);
    outer
}

/// Stands in for a real cell's own sensors having already reported
/// themselves near and in view, through the same `GalleryMessage`
/// route the real `media_preview::tracked` sensors publish through
/// (`crates/ui/main/src/core/views/gallery/view.rs`) - this file's own
/// concern is the `handle_nav_to` hook, not sensor delivery itself
/// (proven elsewhere: `arama-ui-main`'s `sensors_fire_without_a_
/// message_from_the_test.rs`).
fn mark_visible(app: &mut App, path: &std::path::Path) {
    let path = path.to_path_buf();
    let _ = app.update(Message::GalleryMessage(
        gallery::message::Message::CellNear(path.clone(), 1.0),
    ));
    let _ = app.update(Message::GalleryMessage(
        gallery::message::Message::CellInView(path, iced::Size::new(100.0, 100.0), 1.0),
    ));
}

#[test]
fn leaving_explorer_clears_both_visibility_sets_staying_on_it_does_not() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("gallery-visibility-clears-on-page-leave");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let dir = missing_test_path().join("gallery-visibility-clears");

    let mut app = App::new().0;
    app.setup.finished = true;
    let _ = app
        .gallery
        .set_dir_path_thumbnail_path_map(one_file_folder(dir.clone()), 1.0);
    let thumb_path = std::path::PathBuf::from(thumbnail());

    // 1. Staying on Explorer must not clear anything - `handle_nav_to`'s
    // own condition (`self.nav_page == Explorer && page != Explorer`)
    // is false when `page` is Explorer too.
    mark_visible(&mut app, &thumb_path);
    assert!(
        !app.gallery.visibility_is_empty(),
        "this test's own premise: marking a cell near and in view must leave the gallery's \
         visibility sets non-empty"
    );
    let _ = app.update(Message::NavTo(NavPage::Explorer));
    assert!(
        !app.gallery.visibility_is_empty(),
        "navigating to the page the app is already on must not clear visibility - nothing \
         about the gallery's own tree changed"
    );

    // 2. Leaving Explorer for Settings must clear both sets - R17's own
    // fix.
    let _ = app.update(Message::NavTo(NavPage::Settings));
    assert!(
        app.gallery.visibility_is_empty(),
        "leaving Explorer must clear the gallery's visibility sets - its tree is not drawn at \
         all while on Settings, so no sensor could ever report it empty on its own"
    );

    // 3. Returning to Explorer, with nothing re-marked yet, must still
    // read as empty - only a real redraw of the real cells (proven by
    // `sensors_fire_without_a_message_from_the_test.rs`) will refill it,
    // never anything carried over from before the visit to Settings.
    let _ = app.update(Message::NavTo(NavPage::Explorer));
    assert!(
        app.gallery.visibility_is_empty(),
        "returning to Explorer must not resurrect the sets cleared on the way out"
    );

    // 4. Leaving Explorer for Cache must clear too - R17 named both
    // Cache and Settings as pages that draw no gallery at all.
    mark_visible(&mut app, &thumb_path);
    assert!(!app.gallery.visibility_is_empty());
    let _ = app.update(Message::NavTo(NavPage::Cache));
    assert!(
        app.gallery.visibility_is_empty(),
        "leaving Explorer for Cache must clear visibility exactly as leaving for Settings does"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
