//! T087 (RFC 054 §3.5, handoff §6.4, §7): the media focus strip's own
//! roving-focus state - which item is current, ← → clamped without
//! wrapping (handoff §10), and the starting-focus rule ("the current
//! item, or Close if the strip is empty"). Pure `update()` tests, no
//! rendering - see `similar_pairs_dialog/update/tests.rs`'s own doc
//! comment for why this layer, rather than the app's tab-stop
//! inventory, is where these particular properties belong.
//!
//! T110 (review 209 round 4, R18): the visibility-tracking tests that
//! used to live here (`Message::StripScrolled`/`StripRemeasured`, a
//! `Viewport` built and assigned by hand) are replaced by the sensor-
//! message equivalents below - `Message::StripCellNear`/`StripCellInView`
//! /etc. are what a real `iced::widget::Sensor` would publish; these
//! tests send them directly, the same way `Message::Move` already stood
//! in for a real key press.

use arama_env::cache_lookup_strategy::CacheLookupStrategy;
use iced::Size;

use super::super::MediaFocusDialog;
use super::super::message::{Message, Move};
use super::super::types::SimilarMediaItem;
use crate::dialog::similarity_read_outcome::SimilarityReadOutcome;

const SCALE: f32 = 1.0;

fn item(path: &str, similarity: f32) -> SimilarMediaItem {
    SimilarMediaItem {
        path: path.to_string(),
        thumbnail_path: None,
        similarity,
    }
}

fn ready(items: Vec<SimilarMediaItem>) -> Message {
    Message::SimilarMediaReady(SimilarityReadOutcome {
        items,
        had_errors: false,
        nothing_indexed: false,
        ffmpeg_missing_with_videos: false,
    })
}

fn dialog() -> MediaFocusDialog {
    MediaFocusDialog::new(
        std::path::PathBuf::from("/nonexistent-t087-fixture.png"),
        CacheLookupStrategy::default(),
        0.5,
        None,
    )
}

#[test]
fn starts_with_no_current_item_until_a_result_arrives() {
    let dialog = dialog();
    assert_eq!(
        dialog.current_strip_item_path(),
        None,
        "handoff §6.4: focus stays on Close until the strip actually has something in it"
    );
}

#[test]
fn similar_media_ready_sets_current_to_the_first_item_when_non_empty() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![item("a.png", 0.9), item("b.png", 0.8)]), SCALE);
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("a.png")),
        "handoff §6.4: focus starts on the current (first) item once the strip is populated"
    );
}

#[test]
fn similar_media_ready_leaves_no_current_item_when_empty() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![]), SCALE);
    assert_eq!(dialog.current_strip_item_path(), None);
}

#[test]
fn move_right_advances_and_clamps_at_the_last_item_without_wrapping() {
    let mut dialog = dialog();
    let _ = dialog.update(
        ready(vec![
            item("a.png", 0.9),
            item("b.png", 0.8),
            item("c.png", 0.7),
        ]),
        SCALE,
    );

    let _ = dialog.update(Message::Move(Move::Right), SCALE);
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("b.png"))
    );
    let _ = dialog.update(Message::Move(Move::Right), SCALE);
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("c.png"))
    );
    // handoff §10: clamp at the end, never wrap back to the first item.
    let _ = dialog.update(Message::Move(Move::Right), SCALE);
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("c.png"))
    );
}

#[test]
fn move_left_retreats_and_clamps_at_the_first_item_without_wrapping() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![item("a.png", 0.9), item("b.png", 0.8)]), SCALE);
    let _ = dialog.update(Message::Move(Move::Right), SCALE);
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("b.png"))
    );

    let _ = dialog.update(Message::Move(Move::Left), SCALE);
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("a.png"))
    );
    // handoff §10: clamp at the start, never wrap to the last item.
    let _ = dialog.update(Message::Move(Move::Left), SCALE);
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("a.png"))
    );
}

#[test]
fn move_does_nothing_when_the_strip_is_empty() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![]), SCALE);
    let _ = dialog.update(Message::Move(Move::Right), SCALE);
    assert_eq!(dialog.current_strip_item_path(), None);
}

#[test]
fn view_size_toggle_does_nothing_while_the_preview_is_not_shown() {
    // Review 209, R8: handoff §6.3 says the double-click toggle "does
    // nothing visible" while the main image is not `Shown` - toggling
    // `actual_size` with nothing shown would otherwise turn the full
    // sentence's own container into a two-way scrollable, making the
    // words scroll sideways, which is a visible change.
    let mut dialog = dialog();
    assert!(!dialog.actual_size);
    let _ = dialog.update(Message::ViewSizeToggle, SCALE);
    assert!(
        !dialog.actual_size,
        "toggling actual-size while Loading must do nothing"
    );
}

#[test]
fn view_size_toggle_works_once_the_preview_is_shown() {
    let mut dialog = dialog();
    let path = std::path::PathBuf::from("/nonexistent-t087-fixture.png");
    dialog.preview_store.insert_shown_for_test(path, 4);

    assert!(!dialog.actual_size);
    let _ = dialog.update(Message::ViewSizeToggle, SCALE);
    assert!(
        dialog.actual_size,
        "toggling actual-size while Shown must work normally"
    );
}

#[test]
fn select_current_item_sets_the_index_directly() {
    let mut dialog = dialog();
    let _ = dialog.update(
        ready(vec![
            item("a.png", 0.9),
            item("b.png", 0.8),
            item("c.png", 0.7),
        ]),
        SCALE,
    );
    let _ = dialog.update(Message::SelectCurrentItem(2), SCALE);
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("c.png"))
    );
}

/// T110 (review 209 round 4, R18): the inner sensor's own `on_show` -
/// a strip cell reporting itself strictly in view, with its real
/// rendered size, is enough on its own to have it requested; no scroll,
/// no margin, no viewport of any kind is involved in this call at all.
#[test]
fn a_strip_cell_reporting_itself_in_view_is_requested() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![item("a.png", 0.9)]), SCALE);

    let _ = dialog.update(
        Message::StripCellInView(std::path::PathBuf::from("a.png"), Size::new(384.0, 384.0)),
        SCALE,
    );

    assert!(
        dialog
            .strip_preview_store
            .is_requested(std::path::Path::new("a.png")),
        "a.png reported itself in view and must be requested"
    );
}

/// The outer sensor's own `on_show` (the one-screen margin) also
/// requests - see `similar_pairs_dialog/update/tests.rs`'s equivalent
/// for why a size must already be known from somewhere first.
#[test]
fn a_strip_cell_reporting_itself_merely_near_is_requested_once_a_size_is_known() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![item("a.png", 0.9), item("b.png", 0.8)]), SCALE);

    let _ = dialog.update(
        Message::StripCellInView(std::path::PathBuf::from("a.png"), Size::new(384.0, 384.0)),
        SCALE,
    );
    let _ = dialog.update(
        Message::StripCellNear(std::path::PathBuf::from("b.png")),
        SCALE,
    );

    assert!(
        dialog
            .strip_preview_store
            .is_requested(std::path::Path::new("b.png")),
        "b.png is in the one-screen margin and must be requested too"
    );
}

/// T110 (review 209 round 4, R18): a fresh `SimilarMediaReady` result
/// can drop an item this dialog's `strip_visibility` still thinks is
/// wanted - no sensor ever fires `on_hide` for a widget tree position
/// that simply stops existing (`Visibility::retain`'s own doc comment).
/// This proves the prune itself runs - see `similar_pairs_dialog/
/// update/tests.rs`'s equivalent for why this checks `strip_visibility`
/// directly rather than `PreviewStore::is_requested` (budget-driven
/// eviction is a separate concern a two-entry test never reaches).
#[test]
fn a_fresh_disjoint_result_prunes_the_item_it_dropped_from_visibility() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![item("old.png", 0.9)]), SCALE);
    let _ = dialog.update(
        Message::StripCellInView(
            std::path::PathBuf::from("old.png"),
            Size::new(384.0, 384.0),
        ),
        SCALE,
    );
    assert!(
        dialog
            .strip_visibility
            .in_view()
            .contains(&std::path::PathBuf::from("old.png")),
        "sanity: old.png is in view before the fresh result arrives"
    );

    let _ = dialog.update(ready(vec![item("new.png", 0.8)]), SCALE);

    assert!(
        !dialog
            .strip_visibility
            .in_view()
            .contains(&std::path::PathBuf::from("old.png")),
        "old.png left the result entirely and must be pruned from visibility"
    );
}
