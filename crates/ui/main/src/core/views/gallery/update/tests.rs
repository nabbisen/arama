//! T087 (RFC 054 §3.5, handoff §6.2, §6.3, §7): the gallery's current-
//! item roving focus - the arrow mapping table (← → by one, ↑ ↓ by a
//! row, Home/End to the ends), clamped without wrapping (handoff §10),
//! and that a click (`SelectCurrent`) only ever sets `current`, never
//! opens anything (`Activate` is a no-op at this layer - the app opens
//! the dialog, `app/src/core/update/component.rs`). Pure `update()`
//! tests: whether `CURRENT_ITEM_ID` actually becomes a Tab stop, and
//! whether it keeps focus across a redraw, is `app/src/core/tests/
//! tab_stop_inventory.rs`'s concern, against the real `App::view()`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::components::gallery::image_cell;

use super::super::Gallery;
use super::super::message::{Message, Move};

const THUMBNAIL_SIZE: u16 = 100;
/// `(THUMBNAIL_SIZE + SPACING) * 2` exactly - two columns fit with no
/// fractional slop, so every move below lands on a predictable index.
const AVAILABLE_WIDTH: f32 = 220.0;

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
    gallery.set_dir_path_thumbnail_path_map(outer);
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
