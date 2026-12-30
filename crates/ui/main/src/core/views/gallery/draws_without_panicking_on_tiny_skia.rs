//! T110 (handoff §7, §15): "on the software renderer, nothing panics" -
//! a gallery whose map names a deleted thumbnail, drawn through the
//! real headless renderer (`crate::test_support::draws_without_
//! panicking`, a real `draw()` pass, not only `layout()` - see that
//! function's own doc comment for why that distinction matters: iced
//! #3554 item 2's panic is a *draw*-time one), and one real, decodable
//! image so `from_rgba` (`Preview::Shown`) is drawn too.

use std::collections::BTreeMap;
use std::path::PathBuf;

use iced::Size;

use super::Gallery;
use super::message::Message;
use crate::test_support::{collect_text, draws_without_panicking, run_task_for_test};

const THUMBNAIL_SIZE: u16 = 100;

fn one_file_folder(thumbnail_path: &str) -> BTreeMap<PathBuf, BTreeMap<String, String>> {
    let mut inner = BTreeMap::new();
    inner.insert("f0".to_string(), thumbnail_path.to_string());
    let mut outer = BTreeMap::new();
    outer.insert(PathBuf::from("/nonexistent-t110-fixture-dir"), inner);
    outer
}

/// T110 (review 209 round 4, R18): no decode is ever requested before
/// some sensor reports a known cell size (`Gallery::reconcile`'s own
/// doc comment) - stands in for the one `CellInView` a real cell's
/// inner sensor would have sent for the gallery's one item, the same
/// technique `similar_pairs_dialog/draws_without_panicking_on_tiny_
/// skia.rs`'s own `settle` uses, and runs the real decode `Task` this
/// produces to completion, applying every message back.
fn settle(gallery: &mut Gallery, thumbnail_path: &str) {
    let task = gallery.update(Message::CellInView(
        PathBuf::from(thumbnail_path),
        Size::new(THUMBNAIL_SIZE as f32, THUMBNAIL_SIZE as f32),
        1.0,
    ));
    for message in run_task_for_test(task) {
        let _ = gallery.update(message);
    }
}

#[test]
fn a_deleted_thumbnail_draws_without_panicking_and_says_so() {
    let mut gallery = Gallery::default();
    let _ = gallery.set_dir_path_thumbnail_path_map(
        one_file_folder("/nonexistent-t110-fixture-thumb.png"),
        1.0,
    );
    settle(&mut gallery, "/nonexistent-t110-fixture-thumb.png");

    let element = gallery.view(THUMBNAIL_SIZE, 1.0);
    draws_without_panicking(element);
    let texts = collect_text(gallery.view(THUMBNAIL_SIZE, 1.0));
    assert!(
        texts.iter().any(|text| text.contains("No preview")),
        "a cell whose thumbnail file is gone must still say so - rendered texts: {texts:?}"
    );
}

/// Handoff §7's last bullet, for this site: one real decodable image
/// so the `from_rgba` path is drawn too, not only the text-only case
/// above - the same real PNG fixture `app/src/core/tests/gallery_
/// current_item_scroll.rs` already uses for the same reason.
#[test]
fn a_real_decodable_thumbnail_draws_without_panicking() {
    let real_png = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../packaging/icons/hicolor/32x32/io.github.nabbisen.arama.png"
    );
    let mut gallery = Gallery::default();
    let _ = gallery.set_dir_path_thumbnail_path_map(one_file_folder(real_png), 1.0);
    settle(&mut gallery, real_png);

    // Private-field access, legal from this descendant module (same
    // reasoning `update/tests.rs` already relies on elsewhere in this
    // module) - confirms this test's own premise.
    assert!(
        matches!(
            gallery
                .preview_store
                .preview(std::path::Path::new(real_png)),
            arama_ui_widgets::media_preview::Preview::Shown(_)
        ),
        "this test's own premise: the fixture must actually decode, or this is not exercising \
         the from_rgba path at all"
    );
    draws_without_panicking(gallery.view(THUMBNAIL_SIZE, 1.0));
}
