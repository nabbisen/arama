//! T110 (review 209 round 3, R12): confirms `SimilarPairsDialog::
//! SCROLLABLE_ID` resolves to a real, positive-height scrollable in an
//! actual rendered tree - the same "do the numbers exist at all" level
//! `media_focus_dialog::remeasure::tests` and `crate::core::views::
//! gallery::remeasure::tests` (main crate) check for the strip and the
//! gallery, via the same `iced_test::Simulator::find` path.

use iced::advanced::widget::Id;
use iced_test::selector::Target;
use swdir::DirNode;

use super::super::SimilarPairsDialog;
use super::super::types::{SimilarPair, SimilarPairItem};

fn dialog_with_one_pair() -> SimilarPairsDialog {
    let dir_node = DirNode {
        path: std::path::PathBuf::from("/nonexistent-t110-fixture"),
        sub_dirs: vec![],
        files: vec![],
    };
    let pair = SimilarPair {
        left: SimilarPairItem {
            path: "/fixture/left.png".to_string(),
            thumbnail_path: None,
        },
        right: SimilarPairItem {
            path: "/fixture/right.png".to_string(),
            thumbnail_path: None,
        },
        similarity: 0.9,
    };
    SimilarPairsDialog::new(dir_node, Some(vec![pair]), 0.5, None, 1.0)
}

#[test]
fn the_scrollable_id_resolves_to_real_positive_bounds_in_a_rendered_tree() {
    let dialog = dialog_with_one_pair();
    let element = dialog.view();

    let mut simulator = iced_test::Simulator::new(element);
    let target = simulator
        .find(Id::from(SimilarPairsDialog::SCROLLABLE_ID))
        .expect("SCROLLABLE_ID must resolve to a real widget once the list is non-empty");

    assert!(
        matches!(target, Target::Scrollable { .. }),
        "the id names a scrollable widget specifically, not some other kind: {target:?}"
    );
    assert!(
        target.bounds().height > 0.0,
        "the list scrolls vertically - its own bounds must have a positive height: {:?}",
        target.bounds()
    );
}
