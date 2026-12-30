//! T087 (RFC 054 §3.5, handoff §6.4, §7): the similar-pairs list's own
//! roving-focus state - which pair is current, ↑ ↓ clamped without
//! wrapping (handoff §10), and the starting-focus rule ("the first
//! pair, or Close while scanning or empty"). Pure `update()` tests, no
//! rendering - `current_pair_index`/`CURRENT_PAIR_ID` only decide *which*
//! pair's row gets wrapped in a control; whether that control actually
//! becomes a Tab stop is `app/src/core/tests/tab_stop_inventory.rs`'s
//! concern, one layer up, against the real `App::view()`.

use swdir::DirNode;

use super::super::SimilarPairsDialog;
use super::super::message::{Measured, Message, Move};
use super::super::types::{SimilarPair, SimilarPairItem};
use crate::dialog::similar_pairs_dialog::types::EmbeddingsReadyResult;
use crate::dialog::similarity_read_outcome::SimilarityReadOutcome;

fn dir_node() -> DirNode {
    DirNode {
        path: std::path::PathBuf::from("/nonexistent-t087-fixture"),
        sub_dirs: vec![],
        files: vec![],
    }
}

fn pair(left: &str, right: &str, similarity: f32) -> SimilarPair {
    SimilarPair {
        left: SimilarPairItem {
            path: left.to_string(),
            thumbnail_path: None,
        },
        right: SimilarPairItem {
            path: right.to_string(),
            thumbnail_path: None,
        },
        similarity,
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

#[test]
fn starts_with_the_first_pair_current_when_constructed_with_results() {
    let dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![pair("a.png", "b.png", 0.9)]),
        0.5,
        None,
        1.0,
    );
    assert_eq!(
        dialog.current_pair_left_path(),
        Some("a.png".to_string()),
        "handoff §6.4: focus starts on the first pair when there is one"
    );
}

#[test]
fn starts_with_no_current_pair_when_constructed_empty_or_scanning() {
    let scanning = SimilarPairsDialog::new(dir_node(), None, 0.5, None, 1.0);
    assert_eq!(scanning.current_pair_left_path(), None);

    let empty = SimilarPairsDialog::new(dir_node(), Some(vec![]), 0.5, None, 1.0);
    assert_eq!(
        empty.current_pair_left_path(),
        None,
        "handoff §6.4: focus stays on Close while scanning or empty - there is no pair \
         to be current"
    );
}

#[test]
fn embeddings_ready_sets_current_to_first_pair_when_non_empty() {
    let mut dialog = SimilarPairsDialog::new(dir_node(), None, 0.5, None, 1.0);
    assert_eq!(dialog.current_pair_left_path(), None);

    let _ = dialog.update(embeddings_ready(vec![pair("x.png", "y.png", 0.7)]));
    assert_eq!(dialog.current_pair_left_path(), Some("x.png".to_string()));
}

#[test]
fn embeddings_ready_leaves_no_current_pair_when_empty() {
    let mut dialog = SimilarPairsDialog::new(dir_node(), None, 0.5, None, 1.0);
    let _ = dialog.update(embeddings_ready(vec![]));
    assert_eq!(dialog.current_pair_left_path(), None);
}

#[test]
fn move_down_advances_and_clamps_at_the_last_pair_without_wrapping() {
    let mut dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![
            pair("a.png", "a2.png", 0.9),
            pair("b.png", "b2.png", 0.8),
        ]),
        0.5,
        None,
        1.0,
    );
    assert_eq!(dialog.current_pair_left_path(), Some("a.png".to_string()));

    let _ = dialog.update(Message::Move(Move::Down));
    assert_eq!(dialog.current_pair_left_path(), Some("b.png".to_string()));

    // handoff §10: clamp at the end, never wrap back to the first pair.
    let _ = dialog.update(Message::Move(Move::Down));
    assert_eq!(dialog.current_pair_left_path(), Some("b.png".to_string()));
}

#[test]
fn move_up_retreats_and_clamps_at_the_first_pair_without_wrapping() {
    let mut dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![
            pair("a.png", "a2.png", 0.9),
            pair("b.png", "b2.png", 0.8),
        ]),
        0.5,
        None,
        1.0,
    );
    let _ = dialog.update(Message::Move(Move::Down));
    assert_eq!(dialog.current_pair_left_path(), Some("b.png".to_string()));

    let _ = dialog.update(Message::Move(Move::Up));
    assert_eq!(dialog.current_pair_left_path(), Some("a.png".to_string()));

    // handoff §10: clamp at the start, never wrap to the last pair.
    let _ = dialog.update(Message::Move(Move::Up));
    assert_eq!(dialog.current_pair_left_path(), Some("a.png".to_string()));
}

#[test]
fn move_does_nothing_when_there_are_no_pairs() {
    let mut dialog = SimilarPairsDialog::new(dir_node(), Some(vec![]), 0.5, None, 1.0);
    let _ = dialog.update(Message::Move(Move::Down));
    assert_eq!(dialog.current_pair_left_path(), None);
}

#[test]
fn select_current_pair_sets_the_index_directly() {
    let mut dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![
            pair("a.png", "a2.png", 0.9),
            pair("b.png", "b2.png", 0.8),
            pair("c.png", "c2.png", 0.7),
        ]),
        0.5,
        None,
        1.0,
    );
    let _ = dialog.update(Message::SelectCurrentPair(2));
    assert_eq!(dialog.current_pair_left_path(), Some("c.png".to_string()));
}

/// T110 (review 209 round 3, R12): the regression this round exists to
/// fix - a list short enough to fit inside its own scrollable never
/// gets a real `Scrolled` at all (`iced_widget::scrollable`'s own
/// `notify_viewport` returns early whenever content does not exceed
/// the viewport). Before this round, nothing but the current pair was
/// requested until a scroll happened that could not actually happen.
/// `Message::Remeasured` is what now fills `last_viewport` instead,
/// from a real measurement - deliberately far larger than six rows'
/// own drawn height here, the "fits on screen" case R12 names. No
/// `Message::Scrolled` is ever sent in this test.
#[test]
fn a_list_that_fits_on_screen_is_requested_in_full_with_no_scroll_ever_sent() {
    let mut dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![
            pair("a.png", "a2.png", 0.9),
            pair("b.png", "b2.png", 0.8),
            pair("c.png", "c2.png", 0.7),
            pair("d.png", "d2.png", 0.6),
            pair("e.png", "e2.png", 0.5),
            pair("f.png", "f2.png", 0.4),
        ]),
        0.5,
        None,
        1.0,
    );

    let _ = dialog.update(Message::Remeasured(Measured {
        scroll_offset: 0.0,
        viewport_extent: 10_000.0,
        found: true,
    }));

    for file in [
        "a.png", "a2.png", "b.png", "b2.png", "c.png", "c2.png", "d.png", "d2.png", "e.png",
        "e2.png", "f.png", "f2.png",
    ] {
        assert!(
            dialog
                .preview_store
                .is_requested(std::path::Path::new(file)),
            "{file} fits on screen and must be requested even though `Scrolled` never ran"
        );
    }
}

/// T110 (review 209 round 3, R12): the second required case - a real
/// measurement naming a viewport narrower than one row's own extent
/// (`PAIR_ROW_VERTICAL_EXTENT` = 414px: 384 + 20 + 10) must request
/// only the first row and its margin, not every pair - proving this is
/// not "request everything" in disguise.
#[test]
fn a_list_longer_than_screen_requests_only_the_first_row_with_no_scroll_yet() {
    let mut dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![
            pair("a.png", "a2.png", 0.9),
            pair("b.png", "b2.png", 0.8),
            pair("c.png", "c2.png", 0.7),
            pair("d.png", "d2.png", 0.6),
            pair("e.png", "e2.png", 0.5),
            pair("f.png", "f2.png", 0.4),
        ]),
        0.5,
        None,
        1.0,
    );

    let _ = dialog.update(Message::Remeasured(Measured {
        scroll_offset: 0.0,
        // Well under one row's own 414px extent, and under half of it
        // too, so even the margin (one viewport either side) cannot
        // reach the second row.
        viewport_extent: 200.0,
        found: true,
    }));

    for file in ["a.png", "a2.png"] {
        assert!(
            dialog
                .preview_store
                .is_requested(std::path::Path::new(file)),
            "{file} is in the first row and must be requested"
        );
    }
    for file in [
        "b.png", "b2.png", "c.png", "c2.png", "d.png", "d2.png", "e.png", "e2.png", "f.png",
        "f2.png",
    ] {
        assert!(
            !dialog
                .preview_store
                .is_requested(std::path::Path::new(file)),
            "{file} is well past the first row and its margin - requesting it would mean \
             this asked for everything, not the first screen"
        );
    }
}

#[test]
fn moving_past_the_last_scroll_viewport_still_requests_the_current_pair_s_previews() {
    // T110 (handoff §6.4, R9): "a programmatic scroll... counts too" -
    // ↑ ↓ moves `current_pair_index` by keyboard, which snora's own
    // `into_view` then scrolls to without ever firing `Scrolled`.
    // `request_pair_previews` must union the new current pair's own
    // two paths in even though the row sits outside the last real
    // scroll viewport this dialog ever saw.
    let mut dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![
            pair("a.png", "a2.png", 0.9),
            pair("b.png", "b2.png", 0.8),
            pair("c.png", "c2.png", 0.7),
            pair("d.png", "d2.png", 0.6),
            pair("e.png", "e2.png", 0.5),
            pair("f.png", "f2.png", 0.4),
        ]),
        0.5,
        None,
        1.0,
    );
    // A viewport narrow enough that only the first row (414px: 384 +
    // 20 + 10, `PAIR_ROW_VERTICAL_EXTENT`) is on screen or in its
    // margin.
    dialog.last_viewport = Some(crate::media_preview::Viewport {
        scroll_offset: 0.0,
        viewport_extent: 50.0,
    });
    for _ in 0..5 {
        let _ = dialog.update(Message::Move(Move::Down));
    }

    assert_eq!(
        dialog.current_pair_left_path(),
        Some("f.png".to_string()),
        "five Down moves from row 0 over 6 pairs lands on the last one"
    );
    assert!(
        dialog
            .preview_store
            .is_requested(std::path::Path::new("f.png")),
        "the current pair's left preview must be requested even though \
         the last known scroll viewport only ever covered the first row"
    );
    assert!(
        dialog
            .preview_store
            .is_requested(std::path::Path::new("f2.png")),
        "the current pair's right preview must be requested too"
    );
}
