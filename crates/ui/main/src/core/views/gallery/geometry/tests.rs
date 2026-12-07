//! T087 (handoff §6.3, §7): `grid_geometry` is the one function both
//! the view (`gallery/view.rs`'s `grid`) and the arrow-key math
//! (`gallery/update.rs`'s `move_current`) call - these tests exist so a
//! future change to its body cannot silently disagree with either
//! caller, never because the two callers are tested against each other
//! (they call the exact same function with the exact same arguments,
//! so "agreement" is structural, not something a test can fail to
//! notice losing - see this module's own doc comment on that point).

use super::{grid_geometry, move_down, move_up, visual_rows};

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

/// T087 rework (review 202 R1): the pure row-model function on its own.
/// A new row starts both every `columns` entries and whenever the group
/// key changes, even mid-row, so a folder's short last row never
/// continues into the next folder's first row.
mod visual_rows_tests {
    use super::visual_rows;

    #[test]
    fn chunks_a_single_group_by_the_column_count() {
        let keys = [1, 1, 1, 1, 1, 1]; // one folder, 6 entries
        let rows = visual_rows(&keys, 4);
        assert_eq!(rows, vec![vec![0, 1, 2, 3], vec![4, 5]]);
    }

    /// Review 202 R1's own worked example: folder A (5 entries, indices
    /// 0..5), folder B (4 entries, indices 5..9), 4 columns.
    fn two_folder_keys() -> Vec<u8> {
        let mut keys = vec![0u8; 5];
        keys.extend(vec![1u8; 4]);
        keys
    }

    #[test]
    fn starts_a_new_row_at_a_group_boundary_even_mid_row() {
        let rows = visual_rows(&two_folder_keys(), 4);
        assert_eq!(
            rows,
            vec![
                vec![0, 1, 2, 3], // folder A, row0 (full)
                vec![4],          // folder A, row1 (short - the bug this fixes)
                vec![5, 6, 7, 8], // folder B, row0 (full)
            ]
        );
    }

    #[test]
    fn an_empty_slice_produces_no_rows() {
        let keys: [u8; 0] = [];
        assert_eq!(visual_rows(&keys, 4), Vec::<Vec<usize>>::new());
    }

    #[test]
    fn zero_columns_is_treated_as_one() {
        let keys = [1, 1, 1];
        assert_eq!(visual_rows(&keys, 0), vec![vec![0], vec![1], vec![2]]);
    }
}

/// T087 rework (review 202 R1): `move_up`/`move_down` on the row model
/// alone - same column in the neighbouring row, clamped to that row's
/// last item if it is shorter, and no movement past the first/last row
/// (handoff §10: clamped means the current item stays).
mod move_vertically_tests {
    use super::{move_down, move_up, visual_rows};

    /// Review 202 R1's own worked example, as a row model directly
    /// (not re-derived through `Gallery`): rows = `[[0,1,2,3], [4],
    /// [5,6,7,8]]`.
    fn rows() -> Vec<Vec<usize>> {
        let mut keys = vec![0u8; 5];
        keys.extend(vec![1u8; 4]);
        visual_rows(&keys, 4)
    }

    #[test]
    fn down_from_a_short_row_lands_on_the_same_column_in_the_next_row() {
        // index 4 ("A5"): row1, col0 (the short row's only item).
        assert_eq!(move_down(&rows(), 4), 5); // folder B's col0 ("B1")
    }

    #[test]
    fn up_mirrors_down() {
        assert_eq!(move_up(&rows(), 5), 4);
    }

    #[test]
    fn down_clamps_to_a_shorter_next_row_last_item() {
        // index 1 ("A2"): row0, col1. The next row (row1) has only one
        // item, so col1 clamps to its last (and only) item.
        assert_eq!(move_down(&rows(), 1), 4);
    }

    #[test]
    fn up_on_the_first_row_does_nothing() {
        assert_eq!(move_up(&rows(), 1), 1);
    }

    #[test]
    fn down_on_the_last_row_does_nothing() {
        assert_eq!(move_down(&rows(), 6), 6);
    }

    #[test]
    fn an_index_not_in_any_row_is_left_unchanged() {
        assert_eq!(move_up(&rows(), 99), 99);
        assert_eq!(move_down(&rows(), 99), 99);
    }
}
