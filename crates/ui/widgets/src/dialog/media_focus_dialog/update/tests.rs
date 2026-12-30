//! T087 (RFC 054 §3.5, handoff §6.4, §7): the media focus strip's own
//! roving-focus state - which item is current, ← → clamped without
//! wrapping (handoff §10), and the starting-focus rule ("the current
//! item, or Close if the strip is empty"). Pure `update()` tests, no
//! rendering - see `similar_pairs_dialog/update/tests.rs`'s own doc
//! comment for why this layer, rather than the app's tab-stop
//! inventory, is where these particular properties belong.

use arama_env::cache_lookup_strategy::CacheLookupStrategy;

use super::super::MediaFocusDialog;
use super::super::message::{Message, Move, StripMeasured};
use super::super::types::SimilarMediaItem;
use crate::dialog::similarity_read_outcome::SimilarityReadOutcome;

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
        1.0,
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
    let _ = dialog.update(ready(vec![item("a.png", 0.9), item("b.png", 0.8)]));
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("a.png")),
        "handoff §6.4: focus starts on the current (first) item once the strip is populated"
    );
}

#[test]
fn similar_media_ready_leaves_no_current_item_when_empty() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![]));
    assert_eq!(dialog.current_strip_item_path(), None);
}

#[test]
fn move_right_advances_and_clamps_at_the_last_item_without_wrapping() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![
        item("a.png", 0.9),
        item("b.png", 0.8),
        item("c.png", 0.7),
    ]));

    let _ = dialog.update(Message::Move(Move::Right));
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("b.png"))
    );
    let _ = dialog.update(Message::Move(Move::Right));
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("c.png"))
    );
    // handoff §10: clamp at the end, never wrap back to the first item.
    let _ = dialog.update(Message::Move(Move::Right));
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("c.png"))
    );
}

#[test]
fn move_left_retreats_and_clamps_at_the_first_item_without_wrapping() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![item("a.png", 0.9), item("b.png", 0.8)]));
    let _ = dialog.update(Message::Move(Move::Right));
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("b.png"))
    );

    let _ = dialog.update(Message::Move(Move::Left));
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("a.png"))
    );
    // handoff §10: clamp at the start, never wrap to the last item.
    let _ = dialog.update(Message::Move(Move::Left));
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("a.png"))
    );
}

#[test]
fn move_does_nothing_when_the_strip_is_empty() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![]));
    let _ = dialog.update(Message::Move(Move::Right));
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
    let _ = dialog.update(Message::ViewSizeToggle);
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
    let _ = dialog.update(Message::ViewSizeToggle);
    assert!(
        dialog.actual_size,
        "toggling actual-size while Shown must work normally"
    );
}

#[test]
fn select_current_item_sets_the_index_directly() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![
        item("a.png", 0.9),
        item("b.png", 0.8),
        item("c.png", 0.7),
    ]));
    let _ = dialog.update(Message::SelectCurrentItem(2));
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("c.png"))
    );
}

/// T110 (review 209 round 3, R12): the regression this round exists to
/// fix - a strip short enough to fit inside its own scrollable never
/// gets a real `StripScrolled` at all (`iced_widget::scrollable`'s own
/// `notify_viewport` returns early whenever content does not exceed
/// the viewport). Before this round, nothing but the strip's current
/// item was requested until a scroll happened that could not actually
/// happen. `Message::StripRemeasured` is what now fills `strip_last_
/// viewport` instead, from a real measurement - deliberately far
/// larger than six cells' own drawn width here, the "fits on screen"
/// case R12 names. No `Message::StripScrolled` is ever sent in this
/// test.
#[test]
fn a_strip_that_fits_on_screen_is_requested_in_full_with_no_scroll_ever_sent() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![
        item("a.png", 0.9),
        item("b.png", 0.8),
        item("c.png", 0.7),
        item("d.png", 0.6),
        item("e.png", 0.5),
        item("f.png", 0.4),
    ]));

    let _ = dialog.update(Message::StripRemeasured(StripMeasured {
        scroll_offset: 0.0,
        viewport_extent: 10_000.0,
        found: true,
    }));

    for file in ["a.png", "b.png", "c.png", "d.png", "e.png", "f.png"] {
        assert!(
            dialog
                .strip_preview_store
                .is_requested(std::path::Path::new(file)),
            "{file} fits on screen and must be requested even though `StripScrolled` never ran"
        );
    }
}

/// T110 (review 209 round 3, R12): the second required case - a real
/// measurement naming a viewport narrower than one cell's own extent
/// (`CELL_EXTENT` = 404px: 384 + 20 padding) must request only the
/// first cell and its margin, not every item - proving this is not
/// "request everything" in disguise.
#[test]
fn a_strip_longer_than_screen_requests_only_the_first_cell_with_no_scroll_yet() {
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![
        item("a.png", 0.9),
        item("b.png", 0.8),
        item("c.png", 0.7),
        item("d.png", 0.6),
        item("e.png", 0.5),
        item("f.png", 0.4),
    ]));

    let _ = dialog.update(Message::StripRemeasured(StripMeasured {
        scroll_offset: 0.0,
        // Well under one cell's own 404px extent, and under half
        // of it too, so even the margin (one viewport either side)
        // cannot reach the second cell.
        viewport_extent: 200.0,
        found: true,
    }));

    assert!(
        dialog
            .strip_preview_store
            .is_requested(std::path::Path::new("a.png")),
        "the first cell is on screen and must be requested"
    );
    for file in ["b.png", "c.png", "d.png", "e.png", "f.png"] {
        assert!(
            !dialog
                .strip_preview_store
                .is_requested(std::path::Path::new(file)),
            "{file} is well past the first cell and its margin - requesting it would mean \
             this asked for everything, not the first screen"
        );
    }
}

#[test]
fn moving_the_strip_past_the_last_scroll_viewport_still_requests_its_preview() {
    // T110 (handoff §6.4, R9): "a programmatic scroll... counts too" -
    // ← → moves `current_strip_index` by keyboard, which snora's own
    // `into_view` then scrolls to without ever firing `StripScrolled`.
    // `request_strip_previews` must union the new current item in even
    // though it sits outside the last real scroll viewport this dialog
    // ever saw.
    let mut dialog = dialog();
    let _ = dialog.update(ready(vec![
        item("a.png", 0.9),
        item("b.png", 0.8),
        item("c.png", 0.7),
        item("d.png", 0.6),
        item("e.png", 0.5),
        item("f.png", 0.4),
    ]));
    // A viewport narrow enough that only the first cell (404px: 384 +
    // 20 padding, `request_strip_previews`'s own `CELL_EXTENT`) is on
    // screen or in its margin.
    dialog.strip_last_viewport = Some(crate::media_preview::Viewport {
        scroll_offset: 0.0,
        viewport_extent: 50.0,
    });
    let _ = dialog.update(Message::Move(Move::Right)); // index 0 -> 1
    let _ = dialog.update(Message::Move(Move::Right)); // index 1 -> 2
    let _ = dialog.update(Message::Move(Move::Right)); // index 2 -> 3
    let _ = dialog.update(Message::Move(Move::Right)); // index 3 -> 4
    let _ = dialog.update(Message::Move(Move::Right)); // index 4 -> 5

    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("f.png")),
        "five Right moves from index 0 over 6 items lands on the last one"
    );
    assert!(
        dialog
            .strip_preview_store
            .is_requested(std::path::Path::new("f.png")),
        "the current item's preview must be requested even though the \
         last known scroll viewport only ever covered the first cell"
    );
}
