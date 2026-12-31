//! T087 (RFC 054 §3.5, handoff §6.4, §7): the similar-pairs list's own
//! roving-focus state - which pair is current, ↑ ↓ clamped without
//! wrapping (handoff §10), and the starting-focus rule ("the first
//! pair, or Close while scanning or empty"). Pure `update()` tests, no
//! rendering - `current_pair_index`/`CURRENT_PAIR_ID` only decide *which*
//! pair's row gets wrapped in a control; whether that control actually
//! becomes a Tab stop is `app/src/core/tests/tab_stop_inventory.rs`'s
//! concern, one layer up, against the real `App::view()`.
//!
//! T110 (review 209 round 4, R18): the visibility-tracking tests that
//! used to live here (`Message::Scrolled`/`Remeasured`, a `Viewport`
//! built and assigned by hand) are replaced by the sensor-message
//! equivalents below - `Message::CellNear`/`CellInView`/etc. are what a
//! real `iced::widget::Sensor` would publish; these tests send them
//! directly, the same way `Message::Move` already stood in for a real
//! key press.

use iced::Size;
use swdir::DirNode;

use super::super::SimilarPairsDialog;
use super::super::message::{Message, Move};
use super::super::types::{SimilarPair, SimilarPairItem};
use crate::dialog::similar_pairs_dialog::types::EmbeddingsReadyResult;
use crate::dialog::similarity_read_outcome::SimilarityReadOutcome;

const SCALE: f32 = 1.0;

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
    );
    assert_eq!(
        dialog.current_pair_left_path(),
        Some("a.png".to_string()),
        "handoff §6.4: focus starts on the first pair when there is one"
    );
}

#[test]
fn starts_with_no_current_pair_when_constructed_empty_or_scanning() {
    let scanning = SimilarPairsDialog::new(dir_node(), None, 0.5, None);
    assert_eq!(scanning.current_pair_left_path(), None);

    let empty = SimilarPairsDialog::new(dir_node(), Some(vec![]), 0.5, None);
    assert_eq!(
        empty.current_pair_left_path(),
        None,
        "handoff §6.4: focus stays on Close while scanning or empty - there is no pair \
         to be current"
    );
}

#[test]
fn embeddings_ready_sets_current_to_first_pair_when_non_empty() {
    let mut dialog = SimilarPairsDialog::new(dir_node(), None, 0.5, None);
    assert_eq!(dialog.current_pair_left_path(), None);

    let _ = dialog.update(embeddings_ready(vec![pair("x.png", "y.png", 0.7)]), SCALE);
    assert_eq!(dialog.current_pair_left_path(), Some("x.png".to_string()));
}

#[test]
fn embeddings_ready_leaves_no_current_pair_when_empty() {
    let mut dialog = SimilarPairsDialog::new(dir_node(), None, 0.5, None);
    let _ = dialog.update(embeddings_ready(vec![]), SCALE);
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
    );
    assert_eq!(dialog.current_pair_left_path(), Some("a.png".to_string()));

    let _ = dialog.update(Message::Move(Move::Down), SCALE);
    assert_eq!(dialog.current_pair_left_path(), Some("b.png".to_string()));

    // handoff §10: clamp at the end, never wrap back to the first pair.
    let _ = dialog.update(Message::Move(Move::Down), SCALE);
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
    );
    let _ = dialog.update(Message::Move(Move::Down), SCALE);
    assert_eq!(dialog.current_pair_left_path(), Some("b.png".to_string()));

    let _ = dialog.update(Message::Move(Move::Up), SCALE);
    assert_eq!(dialog.current_pair_left_path(), Some("a.png".to_string()));

    // handoff §10: clamp at the start, never wrap to the last pair.
    let _ = dialog.update(Message::Move(Move::Up), SCALE);
    assert_eq!(dialog.current_pair_left_path(), Some("a.png".to_string()));
}

#[test]
fn move_does_nothing_when_there_are_no_pairs() {
    let mut dialog = SimilarPairsDialog::new(dir_node(), Some(vec![]), 0.5, None);
    let _ = dialog.update(Message::Move(Move::Down), SCALE);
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
    );
    let _ = dialog.update(Message::SelectCurrentPair(2), SCALE);
    assert_eq!(dialog.current_pair_left_path(), Some("c.png".to_string()));
}

/// T110 (review 209 round 4, R18): the inner sensor's own `on_show` -
/// an image reporting itself strictly in view, with its real rendered
/// size, is enough on its own to have it requested; no scroll, no
/// margin, no viewport of any kind is involved in this call at all.
#[test]
fn a_cell_reporting_itself_in_view_is_requested() {
    let mut dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![pair("a.png", "a2.png", 0.9)]),
        0.5,
        None,
    );

    let _ = dialog.update(
        Message::CellInView(std::path::PathBuf::from("a.png"), Size::new(224.0, 224.0)),
        SCALE,
    );

    assert!(
        dialog
            .preview_store
            .is_requested(std::path::Path::new("a.png")),
        "a.png reported itself in view and must be requested"
    );
}

/// The outer sensor's own `on_show` (the one-screen margin) also
/// requests - the `Visibility::ordered` margin set is a prefetch, not
/// merely decoration, so entering it alone (`CellNear`, with no
/// `CellInView` at all) must still reach `sync_wanted`. A size must
/// already be known from somewhere (`reconcile`'s own doc comment: no
/// request at all happens before any sensor has ever reported a size),
/// so this test puts one cell in view first, then marks a second one
/// merely near.
#[test]
fn a_cell_reporting_itself_merely_near_is_requested_once_a_size_is_known() {
    let mut dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![
            pair("a.png", "a2.png", 0.9),
            pair("b.png", "b2.png", 0.8),
        ]),
        0.5,
        None,
    );

    let _ = dialog.update(
        Message::CellInView(std::path::PathBuf::from("a.png"), Size::new(224.0, 224.0)),
        SCALE,
    );
    let _ = dialog.update(Message::CellNear(std::path::PathBuf::from("b.png")), SCALE);

    assert!(
        dialog
            .preview_store
            .is_requested(std::path::Path::new("b.png")),
        "b.png is in the one-screen margin and must be requested too"
    );
}

/// T110 (review 209 round 4, R18): a fresh `EmbeddingsReady` result can
/// drop a pair this dialog's `visibility` still thinks is wanted - no
/// sensor ever fires `on_hide` for a widget tree position that simply
/// stops existing (`Visibility::retain`'s own doc comment). This proves
/// the prune itself runs (the dropped pair leaves both of `visibility`'s
/// own sets) rather than silently keeping it forever; `PreviewStore`'s
/// own eviction is a separate, budget-driven concern this test does not
/// reach (`PreviewStore::evict_to_budget`'s own doc comment: it is a
/// no-op while under budget, which a two-entry test always is). The
/// other half of the key regression - that the *new* occupant of that
/// same tree position is asked for once its own sensor reports it, even
/// though the key changed underneath it - is a property of the real
/// `Sensor` widget, not of this `update()` alone, and is covered at the
/// view layer instead (`view/tests.rs`'s key-change test, built on
/// `iced_test::Simulator`).
#[test]
fn a_fresh_disjoint_result_prunes_the_pair_it_dropped_from_visibility() {
    let mut dialog = SimilarPairsDialog::new(
        dir_node(),
        Some(vec![pair("old.png", "old2.png", 0.9)]),
        0.5,
        None,
    );
    let _ = dialog.update(
        Message::CellInView(std::path::PathBuf::from("old.png"), Size::new(224.0, 224.0)),
        SCALE,
    );
    assert!(
        dialog
            .visibility
            .in_view()
            .contains(&std::path::PathBuf::from("old.png")),
        "sanity: old.png is in view before the fresh result arrives"
    );

    let _ = dialog.update(
        embeddings_ready(vec![pair("new.png", "new2.png", 0.8)]),
        SCALE,
    );

    assert!(
        !dialog
            .visibility
            .in_view()
            .contains(&std::path::PathBuf::from("old.png")),
        "old.png left the result entirely and must be pruned from visibility"
    );
}
