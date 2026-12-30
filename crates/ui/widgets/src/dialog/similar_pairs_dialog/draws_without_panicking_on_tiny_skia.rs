//! T110 (handoff §7, §15): "on the software renderer, nothing panics" -
//! the *Similarity pairs* list with one pair whose thumbnail and
//! original both fail to decode, drawn through the real headless
//! renderer (`crate::test_support::draws_without_panicking`, a real
//! `draw()` pass, not only `layout()`), and one real, decodable image
//! so `from_rgba` (`Preview::Shown`) is drawn too - the same reasoning
//! `media_focus_dialog`'s own sibling test file gives for why a real
//! `draw()` matters here specifically.

use swdir::DirNode;

use super::SimilarPairsDialog;
use super::message::Message;
use super::types::{EmbeddingsReadyResult, SimilarPair, SimilarPairItem};
use crate::dialog::similarity_read_outcome::SimilarityReadOutcome;
use crate::test_support::{collect_text, draws_without_panicking, run_task_for_test};

fn dir_node() -> DirNode {
    DirNode {
        path: std::path::PathBuf::from("/nonexistent-t110-fixture"),
        sub_dirs: vec![],
        files: vec![],
    }
}

fn embeddings_ready(pairs: Vec<SimilarPair>) -> Message {
    let total_found = pairs.len();
    Message::EmbeddingsReady(
        0,
        EmbeddingsReadyResult {
            outcome: SimilarityReadOutcome {
                items: pairs,
                had_errors: false,
                nothing_indexed: false,
                ffmpeg_missing_with_videos: false,
            },
            total_found,
        },
    )
}

/// Feeds `dialog` a fresh result and runs the real decode `Task`s this
/// produces to completion, applying every message back - the "its load
/// task run" half of each case below, the same technique `media_focus_
/// dialog`'s sibling test file uses for `default_task()`.
///
/// T110 (review 209 round 4, R18): no decode is ever requested before
/// some sensor reports a known cell size (`reconcile`'s own doc
/// comment - a deliberate no-op, not a guess at one). A real window
/// supplies that through the first redraw after this pair's own
/// `Sensor`s mount; this synthetic test has no widget tree to redraw
/// at all, so it sends the one `CellInView` a real cell's inner sensor
/// would have sent for the pair's own left image, standing in for that
/// first redraw.
fn settle(dialog: &mut SimilarPairsDialog, pairs: Vec<SimilarPair>) {
    let first_left_path = pairs.first().map(|pair| {
        std::path::PathBuf::from(
            pair.left
                .thumbnail_path
                .clone()
                .unwrap_or_else(|| pair.left.path.clone()),
        )
    });
    let task = dialog.update(embeddings_ready(pairs), 1.0);
    for message in run_task_for_test(task) {
        let _ = dialog.update(message, 1.0);
    }
    if let Some(path) = first_left_path {
        let task = dialog.update(
            Message::CellInView(path, iced::Size::new(224.0, 224.0)),
            1.0,
        );
        for message in run_task_for_test(task) {
            let _ = dialog.update(message, 1.0);
        }
    }
}

#[test]
fn a_pair_with_no_thumbnail_and_no_decodable_original_draws_without_panicking() {
    let mut dialog = SimilarPairsDialog::new(dir_node(), None, 0.0, None);
    // "one missing thumbnail and no original" (handoff §7): the
    // thumbnail path given does not exist, and the fallback (the
    // original `path`) does not either - `pair_decode_paths` has
    // nothing decodable to reach for on either side.
    let pair = SimilarPair {
        left: SimilarPairItem {
            path: "/nonexistent-t110-fixture-left.jpg".to_string(),
            thumbnail_path: Some("/nonexistent-t110-fixture-left-thumb.jpg".to_string()),
        },
        right: SimilarPairItem {
            path: "/nonexistent-t110-fixture-right.jpg".to_string(),
            thumbnail_path: None,
        },
        similarity: 0.9,
    };
    settle(&mut dialog, vec![pair]);

    draws_without_panicking(dialog.view());
    let texts = collect_text(dialog.view());
    assert!(
        texts.iter().any(|text| text.contains("No preview")),
        "a pair whose images cannot decode must still say so - rendered texts: {texts:?}"
    );
}

/// Handoff §7's last bullet, for this site: one real decodable image
/// (reused on both sides of the one pair) so the `from_rgba` path is
/// drawn too, not only the text-only case above.
#[test]
fn a_pair_of_real_decodable_images_draws_without_panicking() {
    let real_png = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../packaging/icons/hicolor/32x32/io.github.nabbisen.arama.png"
    );
    let mut dialog = SimilarPairsDialog::new(dir_node(), None, 0.0, None);
    let pair = SimilarPair {
        left: SimilarPairItem {
            path: real_png.to_string(),
            thumbnail_path: None,
        },
        right: SimilarPairItem {
            path: real_png.to_string(),
            thumbnail_path: None,
        },
        similarity: 0.9,
    };
    settle(&mut dialog, vec![pair]);

    // Private-field access, legal from this descendant module (same
    // reasoning `update/tests.rs` already relies on elsewhere in this
    // module) - confirms this test's own premise.
    assert!(
        matches!(
            dialog.preview_store.preview(std::path::Path::new(real_png)),
            crate::media_preview::Preview::Shown(_)
        ),
        "this test's own premise: the fixture must actually decode, or this is not exercising \
         the from_rgba path at all"
    );
    draws_without_panicking(dialog.view());
}
