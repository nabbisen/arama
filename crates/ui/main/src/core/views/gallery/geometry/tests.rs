//! T087 (handoff §6.3, §7): `grid_geometry` is the one function both
//! the view (`gallery/view.rs`'s `grid`) and the arrow-key math
//! (`gallery/update.rs`'s `move_current`) call - these tests exist so a
//! future change to its body cannot silently disagree with either
//! caller, never because the two callers are tested against each other
//! (they call the exact same function with the exact same arguments,
//! so "agreement" is structural, not something a test can fail to
//! notice losing - see this module's own doc comment on that point).

use super::grid_geometry;

/// The exact formula this replaced (`view.rs`'s old inline `num_cols`,
/// before this task - see the handoff §6.3 and the T087 diff against
/// `origin/main`), reproduced independently here so a change to
/// `grid_geometry`'s body that quietly changes its answer is caught
/// without this test knowing anything about `grid_geometry`'s own
/// implementation.
fn expected_columns(available_width: f32, thumbnail_size: u16, gap: u16) -> usize {
    let item_width = (thumbnail_size + gap) as f32;
    ((available_width / item_width).floor() as usize).max(1)
}

#[test]
fn matches_the_original_inline_formula_across_a_range_of_widths() {
    let thumbnail_size = 150u16;
    let gap = 10u16;
    for width_px in [0, 1, 100, 159, 160, 161, 320, 480, 800, 1920, 3840] {
        let width = width_px as f32;
        let geometry = grid_geometry(width, thumbnail_size, gap);
        assert_eq!(
            geometry.columns,
            expected_columns(width, thumbnail_size, gap),
            "disagreement at width {width_px}px"
        );
    }
}

#[test]
fn matches_the_original_inline_formula_across_a_range_of_thumbnail_sizes() {
    let width = 1000.0;
    let gap = 10u16;
    for thumbnail_size in [32u16, 64, 96, 128, 150, 200, 256, 400] {
        let geometry = grid_geometry(width, thumbnail_size, gap);
        assert_eq!(
            geometry.columns,
            expected_columns(width, thumbnail_size, gap),
            "disagreement at thumbnail_size {thumbnail_size}px"
        );
    }
}

/// Handoff §7: arrow-mapping table property - a single column never
/// disappears just because the window is narrower than one thumbnail
/// (no 0-column grid for `Move::Up`/`Move::Down` to divide by).
#[test]
fn never_reports_fewer_than_one_column_even_when_narrower_than_one_cell() {
    let geometry = grid_geometry(10.0, 150, 10);
    assert_eq!(geometry.columns, 1);

    let geometry = grid_geometry(0.0, 150, 10);
    assert_eq!(geometry.columns, 1);
}

/// `cell_width` is always `thumbnail_size` today (RFC 055 not yet
/// adopted - handoff §5): this is the one assertion that would need to
/// change the day that stops being true, named so it is found rather
/// than assumed.
#[test]
fn cell_width_is_the_thumbnail_size_until_rfc_055_lands() {
    let geometry = grid_geometry(1000.0, 128, 10);
    assert_eq!(geometry.cell_width, 128);
}

/// A full-width row: exactly `columns` cells fit with no remainder -
/// the simplest sanity check that the division itself is right, not
/// just structurally equal to a parallel copy of the same formula.
#[test]
fn exact_multiple_width_fits_the_expected_whole_number_of_columns() {
    let thumbnail_size = 100u16;
    let gap = 0u16;
    let geometry = grid_geometry(500.0, thumbnail_size, gap);
    assert_eq!(geometry.columns, 5);
}
