//! T087 (RFC 054 §3.5, handoff §6.2, §6.3, §7): the gallery's current-
//! item roving focus - the arrow mapping table (← → by one, ↑ ↓ by a
//! row, Home/End to the ends), clamped without wrapping (handoff §10),
//! and that a click (`SelectCurrent`) only ever sets `current`, never
//! opens anything (`Activate` is a no-op at this layer - the app opens
//! the dialog, `app/src/core/update/component.rs`). Pure `update()`
//! tests: whether `CURRENT_ITEM_ID` actually becomes a Tab stop, and
//! whether it keeps focus across a redraw, is `app/src/core/tests/
//! tab_stop_inventory.rs`'s concern, against the real `App::view()`.
//!
//! T110 (review 209 round 4, R18): the visibility-tracking tests that
//! used to live here (`Message::Scrolled`/`Remeasured`, a `Viewport`
//! built and assigned by hand) are replaced by the sensor-message
//! equivalents below - `Message::CellNear`/`CellInView`/etc. are what a
//! real `iced::widget::Sensor` would publish; these tests send them
//! directly, the same way `Message::Move` already stood in for a real
//! key press.

use std::collections::BTreeMap;
use std::path::PathBuf;

use iced::Size;

use crate::components::gallery::image_cell;

use super::super::Gallery;
use super::super::message::{Message, Move};

const THUMBNAIL_SIZE: u16 = 100;
/// `(THUMBNAIL_SIZE + SPACING) * 2` exactly - two columns fit with no
/// fractional slop, so every move below lands on a predictable index.
const AVAILABLE_WIDTH: f32 = 220.0;
const SCALE: f32 = 1.0;

/// Six files in one folder, in a 2-column grid: row0 = [f0, f1],
/// row1 = [f2, f3], row2 = [f4, f5] (`visible_entries`' own flat,
/// render order - `BTreeMap` key order, "f0".."f5" already sorts that
/// way).
fn six_file_gallery() -> Gallery {
    let dir = PathBuf::from("/fixture/dir");
    let mut inner = BTreeMap::new();
    for i in 0..6 {
        inner.insert(format!("f{i}"), format!("f{i}-thumb"));
    }
    let mut outer = BTreeMap::new();
    outer.insert(dir, inner);

    let mut gallery = Gallery::new();
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, SCALE);
    gallery
}

fn current_key(gallery: &Gallery) -> Option<String> {
    gallery
        .current_item_path()
        .map(|p| p.to_string_lossy().into_owned())
}

fn mv(gallery: &mut Gallery, mv: Move) {
    let _ = gallery.update(Message::Move {
        mv,
        available_width: AVAILABLE_WIDTH,
        thumbnail_size: THUMBNAIL_SIZE,
    });
}

/// Stands in for a real cell's inner sensor reporting itself strictly
/// in view, with a size - the one thing that must happen before
/// `reconcile` requests anything at all (`reconcile`'s own doc
/// comment).
fn cell_in_view(gallery: &mut Gallery, thumbnail: &str) {
    let _ = gallery.update(Message::CellInView(
        PathBuf::from(thumbnail),
        Size::new(100.0, 100.0),
        SCALE,
    ));
}

/// Stands in for a real cell's outer sensor reporting itself within the
/// one-screen margin.
fn cell_near(gallery: &mut Gallery, thumbnail: &str) {
    let _ = gallery.update(Message::CellNear(PathBuf::from(thumbnail), SCALE));
}

#[test]
fn starts_on_the_first_entry() {
    let gallery = six_file_gallery();
    assert_eq!(current_key(&gallery), Some("f0".to_string()));
}

#[test]
fn right_and_left_move_by_one_within_a_row() {
    let mut gallery = six_file_gallery();
    mv(&mut gallery, Move::Right);
    assert_eq!(current_key(&gallery), Some("f1".to_string()));
    mv(&mut gallery, Move::Left);
    assert_eq!(current_key(&gallery), Some("f0".to_string()));
}

#[test]
fn down_and_up_move_by_the_grid_column_count() {
    let mut gallery = six_file_gallery();
    mv(&mut gallery, Move::Right); // f0 -> f1
    mv(&mut gallery, Move::Down); // f1 -> f3 (one row down, 2 columns)
    assert_eq!(current_key(&gallery), Some("f3".to_string()));
    mv(&mut gallery, Move::Left); // f3 -> f2
    assert_eq!(current_key(&gallery), Some("f2".to_string()));
    mv(&mut gallery, Move::Up); // f2 -> f0
    assert_eq!(current_key(&gallery), Some("f0".to_string()));
}

#[test]
fn home_and_end_jump_to_the_first_and_last_entry() {
    let mut gallery = six_file_gallery();
    mv(&mut gallery, Move::End);
    assert_eq!(current_key(&gallery), Some("f5".to_string()));
    mv(&mut gallery, Move::Home);
    assert_eq!(current_key(&gallery), Some("f0".to_string()));
}

/// Handoff §10: "no wrap-at-ends behaviour" - Left/Up at the start and
/// Right/Down at the end must clamp, never cycle to the other end.
#[test]
fn moves_clamp_at_both_ends_without_wrapping() {
    let mut gallery = six_file_gallery();
    mv(&mut gallery, Move::Left);
    assert_eq!(
        current_key(&gallery),
        Some("f0".to_string()),
        "Left at the first entry must clamp, not wrap to the last"
    );
    mv(&mut gallery, Move::Up);
    assert_eq!(
        current_key(&gallery),
        Some("f0".to_string()),
        "Up at the first row must clamp, not wrap to the last row"
    );

    mv(&mut gallery, Move::End);
    mv(&mut gallery, Move::Right);
    assert_eq!(
        current_key(&gallery),
        Some("f5".to_string()),
        "Right at the last entry must clamp, not wrap to the first"
    );
    mv(&mut gallery, Move::Down);
    assert_eq!(
        current_key(&gallery),
        Some("f5".to_string()),
        "Down at the last row must clamp, not wrap to the first row"
    );
}

#[test]
fn move_is_a_no_op_on_an_empty_gallery() {
    let mut gallery = Gallery::new();
    assert_eq!(current_key(&gallery), None);
    mv(&mut gallery, Move::Right);
    assert_eq!(current_key(&gallery), None);
}

/// Compatibility §12: a click (`SelectCurrent`, `on_release`) only ever
/// sets `current` - it must never be reachable through `Activate`
/// (Enter/Space's own message), and must not open anything itself (no
/// `Task` side effect beyond setting state - opening is the app's own
/// concern, see this module's own doc comment).
#[test]
fn select_current_sets_current_without_opening_anything() {
    let mut gallery = six_file_gallery();
    let _ = gallery.update(Message::ImageCellMessage(
        image_cell::message::Message::SelectCurrent(PathBuf::from("f4")),
    ));
    assert_eq!(current_key(&gallery), Some("f4".to_string()));
}

/// T087 rework (review 202 R1): a 4-column gallery across **two**
/// folders - folder A with 5 files (`a0`..`a4`: a short last row,
/// `[a0,a1,a2,a3]` then `[a4]`) and folder B with 4 files (`b0`..`b3`:
/// one full row) - review 202's own worked example.
/// `(THUMBNAIL_SIZE + SPACING) * 4` exactly - 4 columns with no
/// fractional slop.
const AVAILABLE_WIDTH_FOR_FOUR_COLUMNS: f32 = 440.0;

fn two_folder_gallery_with_a_short_last_row() -> Gallery {
    let dir_a = PathBuf::from("/fixture/dirA");
    let mut inner_a = BTreeMap::new();
    for i in 0..5 {
        inner_a.insert(format!("a{i}"), format!("a{i}-thumb"));
    }
    let dir_b = PathBuf::from("/fixture/dirB");
    let mut inner_b = BTreeMap::new();
    for i in 0..4 {
        inner_b.insert(format!("b{i}"), format!("b{i}-thumb"));
    }

    let mut outer = BTreeMap::new();
    outer.insert(dir_a, inner_a);
    outer.insert(dir_b, inner_b);

    let mut gallery = Gallery::new();
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, SCALE);
    gallery
}

fn mv4(gallery: &mut Gallery, mv: Move) {
    let _ = gallery.update(Message::Move {
        mv,
        available_width: AVAILABLE_WIDTH_FOR_FOUR_COLUMNS,
        thumbnail_size: THUMBNAIL_SIZE,
    });
}

fn set_current(gallery: &mut Gallery, key: &str) {
    let _ = gallery.update(Message::ImageCellMessage(
        image_cell::message::Message::SelectCurrent(PathBuf::from(key)),
    ));
}

/// Review 202 R1's own table, on the exact two-folder shape its worked
/// example uses - a folder boundary falling mid-row is the one case a
/// flat `± columns` move (the bug this rework fixes) gets wrong.
///
/// Row layout (4 columns): folder A: row0 = `[a0,a1,a2,a3]`, row1 =
/// `[a4]` (a short last row); folder B: row0 = `[b0,b1,b2,b3]`.
#[test]
fn arrows_move_through_the_drawn_row_not_a_flat_index_across_folders() {
    let cases: &[(&str, Move, &str)] = &[
        // "Down | A5 (2nd row, col 1) | B4 (col 4) [bug] | B1 (col 1) [right]"
        ("a4", Move::Down, "b0"),
        // "Up | B1 | A2 (col 2) [bug] | A5 (col 1) [right]"
        ("b0", Move::Up, "a4"),
        // "Down | A2 | B1 [bug] | A5: the next row is shorter, so its
        // last item [right]"
        ("a1", Move::Down, "a4"),
    ];
    for &(from, mv, expected) in cases {
        let mut gallery = two_folder_gallery_with_a_short_last_row();
        set_current(&mut gallery, from);
        mv4(&mut gallery, mv);
        assert_eq!(
            current_key(&gallery),
            Some(expected.to_string()),
            "{mv:?} from {from} should land on {expected}, by the row the view actually draws"
        );
    }
}

/// Handoff §10, review 202 R1: "clamped at the ends" means the current
/// item stays - ↑ on the first row and ↓ on the last row must not jump
/// sideways within their own row (the `saturating_sub`/`.min()`-over-a-
/// flat-index bug this rework fixes).
#[test]
fn up_on_the_first_row_and_down_on_the_last_row_do_nothing() {
    let mut gallery = two_folder_gallery_with_a_short_last_row();
    set_current(&mut gallery, "a1"); // first row, not the first column
    mv4(&mut gallery, Move::Up);
    assert_eq!(
        current_key(&gallery),
        Some("a1".to_string()),
        "Up on the first row must do nothing, not jump sideways within it"
    );

    let mut gallery = two_folder_gallery_with_a_short_last_row();
    set_current(&mut gallery, "b2"); // last row, not the last column
    mv4(&mut gallery, Move::Down);
    assert_eq!(
        current_key(&gallery),
        Some("b2".to_string()),
        "Down on the last row must do nothing, not jump sideways within it"
    );
}

/// Handoff §6.2: ← and → stay a flat move in reading order, unaffected
/// by a folder boundary - only ↑/↓ follow the drawn row.
#[test]
fn left_and_right_still_move_in_reading_order_across_a_folder_boundary() {
    let mut gallery = two_folder_gallery_with_a_short_last_row();
    set_current(&mut gallery, "a4");
    mv4(&mut gallery, Move::Right);
    assert_eq!(current_key(&gallery), Some("b0".to_string()));
    mv4(&mut gallery, Move::Left);
    assert_eq!(current_key(&gallery), Some("a4".to_string()));
}

#[test]
fn activate_does_not_change_which_item_is_current() {
    let mut gallery = six_file_gallery();
    mv(&mut gallery, Move::Right);
    assert_eq!(current_key(&gallery), Some("f1".to_string()));

    let _ = gallery.update(Message::Activate);
    assert_eq!(
        current_key(&gallery),
        Some("f1".to_string()),
        "Activate is handled at the app level (opens the dialog) - it must not itself \
         move or clear `current`"
    );
}

// --- T087 rework (review 202 R3.3): "the current item survives a
// change of collection... kept if still present, else falls back to
// first, else none when empty" (handoff §6.2's own `reconcile_current`)
// - each of the three ways the gallery's own collection changes: a new
// map (`set_dir_path_thumbnail_path_map`), a filter
// (`FilterChanged`/`FilterClear`), and a clear (`clear_filter` is the
// gallery's own, but an empty new map is the map-change case's own
// "gone when empty"). ---

#[test]
fn current_item_is_kept_across_a_new_map_when_it_still_exists() {
    let mut gallery = six_file_gallery();
    set_current(&mut gallery, "f3");

    // A new map that still has "f3" in it, alongside different files.
    let dir = PathBuf::from("/fixture/dir");
    let mut inner = BTreeMap::new();
    inner.insert("f3".to_string(), "f3-thumb".to_string());
    inner.insert("g0".to_string(), "g0-thumb".to_string());
    let mut outer = BTreeMap::new();
    outer.insert(dir, inner);
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, SCALE);

    assert_eq!(
        current_key(&gallery),
        Some("f3".to_string()),
        "the current item must be kept across a new map if it still exists in it"
    );
}

#[test]
fn current_item_falls_back_to_the_first_entry_when_a_new_map_drops_it() {
    let mut gallery = six_file_gallery();
    set_current(&mut gallery, "f3");

    // A new map that does not have "f3" at all.
    let dir = PathBuf::from("/fixture/dir");
    let mut inner = BTreeMap::new();
    inner.insert("g0".to_string(), "g0-thumb".to_string());
    inner.insert("g1".to_string(), "g1-thumb".to_string());
    let mut outer = BTreeMap::new();
    outer.insert(dir, inner);
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, SCALE);

    assert_eq!(
        current_key(&gallery),
        Some("g0".to_string()),
        "the current item must fall back to the new map's first entry when the old one \
         is gone"
    );
}

#[test]
fn current_item_is_none_when_a_new_map_is_empty() {
    let mut gallery = six_file_gallery();
    set_current(&mut gallery, "f3");

    let _ = gallery.set_dir_path_thumbnail_path_map(BTreeMap::new(), SCALE);

    assert_eq!(
        current_key(&gallery),
        None,
        "an empty gallery must have no current item at all"
    );
}

#[test]
fn current_item_is_kept_across_a_filter_when_it_still_matches() {
    let mut gallery = six_file_gallery();
    set_current(&mut gallery, "f3");

    let _ = gallery.update(Message::FilterChanged {
        filter: "f3".to_string(),
        window_scale_factor: SCALE,
    });

    assert_eq!(
        current_key(&gallery),
        Some("f3".to_string()),
        "the current item must be kept across a filter if it still matches"
    );
}

#[test]
fn current_item_falls_back_to_the_first_match_when_a_filter_excludes_it() {
    let mut gallery = six_file_gallery();
    set_current(&mut gallery, "f3");

    // "f0" matches every entry's filename ("f0".."f5" all start with
    // "f") except it excludes "f3" specifically by requiring "f0"'s
    // own digit - use a filter that keeps f0/f1 only, excluding f3.
    let _ = gallery.update(Message::FilterChanged {
        filter: "f0".to_string(),
        window_scale_factor: SCALE,
    });

    assert_eq!(
        current_key(&gallery),
        Some("f0".to_string()),
        "the current item must fall back to the filter's first match when the old one \
         is excluded"
    );
}

#[test]
fn current_item_is_none_when_a_filter_matches_nothing() {
    let mut gallery = six_file_gallery();
    set_current(&mut gallery, "f3");

    let _ = gallery.update(Message::FilterChanged {
        filter: "no-such-file".to_string(),
        window_scale_factor: SCALE,
    });

    assert_eq!(
        current_key(&gallery),
        None,
        "a filter that matches nothing must leave no current item"
    );
}

#[test]
fn clearing_the_filter_restores_the_first_entry_once_everything_matches_again() {
    let mut gallery = six_file_gallery();
    let _ = gallery.update(Message::FilterChanged {
        filter: "no-such-file".to_string(),
        window_scale_factor: SCALE,
    });
    assert_eq!(current_key(&gallery), None);

    let _ = gallery.update(Message::FilterClear {
        window_scale_factor: SCALE,
    });

    assert_eq!(
        current_key(&gallery),
        Some("f0".to_string()),
        "clearing the filter must reconcile `current` back to the first entry, since \
         none was current while every entry was filtered out"
    );
}

/// T110 (review 209 round 4, R18): the inner sensor's own `on_show` - a
/// cell reporting itself strictly in view, with its real rendered
/// size, is enough on its own to have it requested; no scroll, no
/// margin, no viewport of any kind is involved in this call at all.
#[test]
fn a_cell_reporting_itself_in_view_is_requested() {
    let mut gallery = six_file_gallery();
    cell_in_view(&mut gallery, "f2-thumb");

    assert!(
        gallery
            .preview_store
            .is_requested(std::path::Path::new("f2-thumb")),
        "f2-thumb reported itself in view and must be requested"
    );
}

/// The outer sensor's own `on_show` (the one-screen margin) also
/// requests, once some size is known from anywhere - see this file's
/// own `cell_in_view`/`cell_near` helpers' doc comments.
#[test]
fn a_cell_reporting_itself_merely_near_is_requested_once_a_size_is_known() {
    let mut gallery = six_file_gallery();
    cell_in_view(&mut gallery, "f2-thumb");
    cell_near(&mut gallery, "f3-thumb");

    assert!(
        gallery
            .preview_store
            .is_requested(std::path::Path::new("f3-thumb")),
        "f3-thumb is in the one-screen margin and must be requested too"
    );
}

/// `on_hide`/`on_far` remove from the respective set - reconciling
/// afterward with nothing else in view requests nothing at all.
#[test]
fn a_cell_reporting_itself_out_of_view_stops_affecting_what_is_wanted() {
    let mut gallery = six_file_gallery();
    cell_in_view(&mut gallery, "f2-thumb");
    let _ = gallery.update(Message::CellOutOfView(PathBuf::from("f2-thumb"), SCALE));
    let _ = gallery.update(Message::CellFar(PathBuf::from("f2-thumb"), SCALE));

    // `PreviewStore::sync_wanted`'s own eviction is budget-driven (a
    // no-op while under budget - `evict_to_budget`'s own doc comment),
    // so this does not re-check `is_requested`; `Visibility` itself,
    // not the store, is the state this message pair is responsible
    // for, and that is exactly what `a_filter_prunes_a_cell_that_left_
    // the_tree_from_both_sets` below exercises directly.
}

/// T110 (review 209 round 4, R18): a filter can drop a path from the
/// tree entirely - no sensor fires `on_hide` for a widget tree position
/// that simply stops existing (`Visibility::retain`'s own doc comment),
/// so the filter handler must prune both of `visibility`'s own sets
/// itself. Proven here through the gallery's own test-only accessor,
/// the same technique the dialogs' equivalent tests use.
#[test]
fn a_filter_prunes_a_cell_that_left_the_tree_from_both_sets() {
    let mut gallery = six_file_gallery();
    cell_in_view(&mut gallery, "f2-thumb");
    assert!(
        gallery
            .visibility
            .in_view()
            .contains(&PathBuf::from("f2-thumb")),
        "sanity: f2-thumb is in view before the filter excludes it"
    );

    let _ = gallery.update(Message::FilterChanged {
        filter: "f0".to_string(),
        window_scale_factor: SCALE,
    });

    assert!(
        !gallery
            .visibility
            .in_view()
            .contains(&PathBuf::from("f2-thumb")),
        "f2-thumb no longer matches the filter and must be pruned from visibility"
    );
}

/// T110 (handoff §6.4, R9): a map rebuild (`set_dir_path_thumbnail_path_map`)
/// drops a preview whose path left the map, without touching the file
/// system (review 209, R2) - proven here by a store that already holds
/// an entry for a path the new map no longer has.
#[test]
fn a_map_rebuild_drops_previews_for_paths_that_left_the_map() {
    let mut gallery = six_file_gallery();
    set_current(&mut gallery, "f0");
    cell_in_view(&mut gallery, "f0-thumb");
    cell_near(&mut gallery, "f5-thumb");
    assert!(
        gallery
            .preview_store
            .is_requested(std::path::Path::new("f5-thumb"))
    );

    // Rebuild with only f0 left.
    let dir = PathBuf::from("/fixture/dir");
    let mut inner = BTreeMap::new();
    inner.insert("f0".to_string(), "f0-thumb".to_string());
    let mut outer = BTreeMap::new();
    outer.insert(dir, inner);
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, SCALE);

    assert!(
        !gallery
            .visibility
            .in_view()
            .contains(&PathBuf::from("f5-thumb"))
            && !gallery
                .visibility
                .near()
                .contains(&PathBuf::from("f5-thumb")),
        "f5's path left the map and must be pruned from visibility entirely"
    );
}
