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

/// T110 (review 209 round 3, R14): `layout_pieces` and the heading-
/// aware `visible_item_range`/`wanted_item_range` built on it - the
/// gallery's own replacement for `media_preview::visible_range`'s
/// uniform-grid assumption, which does not know about folder headings
/// or a folder's own short last row.
mod layout_tests {
    use super::super::{LayoutPiece, layout_pieces, visible_item_range, wanted_item_range};
    use arama_ui_widgets::media_preview::Viewport;

    /// Review 202 R1's own worked example again: folder A (5 entries,
    /// indices 0..5), folder B (4 entries, indices 5..9), 4 columns -
    /// rows `[[0,1,2,3], [4], [5,6,7,8]]`, so the drawn sequence must be
    /// Heading, Row(0..4), Row(4..5), Heading, Row(5..9).
    fn two_folder_keys() -> Vec<u8> {
        let mut keys = vec![0u8; 5];
        keys.extend(vec![1u8; 4]);
        keys
    }

    #[test]
    fn a_heading_is_inserted_once_per_folder_before_its_own_first_row() {
        let pieces = layout_pieces(&two_folder_keys(), 4);
        assert_eq!(
            pieces,
            vec![
                LayoutPiece::Heading,
                LayoutPiece::Row(0..4),
                LayoutPiece::Row(4..5),
                LayoutPiece::Heading,
                LayoutPiece::Row(5..9),
            ]
        );
    }

    #[test]
    fn an_empty_slice_produces_no_pieces() {
        let keys: [u8; 0] = [];
        assert_eq!(layout_pieces(&keys, 4), Vec::<LayoutPiece>::new());
    }

    /// One folder only - still gets its own heading (handoff capture
    /// `07-indexing-settled.png` shows this is true even for a single
    /// folder; `layout_pieces` must agree, not assume a heading only
    /// appears from the second folder on).
    #[test]
    fn a_single_folder_still_gets_a_heading() {
        let keys = [0u8, 0, 0];
        let pieces = layout_pieces(&keys, 4);
        assert_eq!(pieces, vec![LayoutPiece::Heading, LayoutPiece::Row(0..3)]);
    }

    /// A viewport scrolled past the first folder entirely, landing on
    /// the second folder's row - without heading-aware positioning this
    /// would be computed as `(scroll_offset / row_slot)`, which (ignoring
    /// the first folder's heading and short last row) lands one row too
    /// early. One folder (5 items, 1 column so every item is its own
    /// row), heading_slot = 30, row_slot = 50: folder A occupies
    /// `30 + 5*50 = 280px`, folder B's heading starts at `280`, folder
    /// B's first item at `310`.
    #[test]
    fn a_viewport_past_a_folder_boundary_lands_on_the_right_item_not_one_row_early() {
        let mut keys = vec![0u8; 5];
        keys.extend(vec![1u8; 2]);
        let viewport = Viewport {
            scroll_offset: 320.0, // inside folder B's first row (310..360)
            viewport_extent: 1.0,
        };
        let visible = visible_item_range(&keys, 1, 30.0, 50.0, viewport);
        assert_eq!(
            visible,
            5..6,
            "a naive uniform-grid read (320 / 50 = row 6, item 6) would \
             land on folder B's *second* item instead of its first"
        );
    }

    #[test]
    fn wanted_extends_the_visible_range_by_one_viewport_either_side() {
        let keys = vec![0u8; 10];
        let viewport = Viewport {
            scroll_offset: 130.0,
            viewport_extent: 50.0,
        };
        // heading_slot = 30, row_slot = 50 (1 column: one item per row).
        let visible = visible_item_range(&keys, 1, 30.0, 50.0, viewport);
        let wanted = wanted_item_range(&keys, 1, 30.0, 50.0, viewport);
        assert!(wanted.start <= visible.start);
        assert!(wanted.end >= visible.end);
        assert!(
            wanted.len() > visible.len(),
            "the margin must add at least one item on some side for a \
             10-item column with room to prefetch into"
        );
    }

    /// R14's own required test: 50 folders of uneven sizes, a viewport
    /// positioned near the end of a long tree - the requested visible
    /// set must equal exactly the cells whose rows intersect the
    /// viewport, independent reference computed by directly summing
    /// slot heights (not by calling `layout_pieces` a second time -
    /// that would just test the function against itself).
    #[test]
    fn fifty_uneven_folders_near_the_end_requests_exactly_the_intersecting_cells() {
        const COLUMNS: usize = 3;
        const HEADING_SLOT: f32 = 24.0;
        const ROW_SLOT: f32 = 110.0;

        // 50 folders, sizes 1..=50 (uneven - most have a short last row
        // under 3 columns), items numbered globally in folder order.
        let mut keys: Vec<usize> = Vec::new();
        let mut folder_item_ranges: Vec<std::ops::Range<usize>> = Vec::new();
        for folder in 0..50usize {
            let size = folder + 1;
            let start = keys.len();
            keys.extend(std::iter::repeat_n(folder, size));
            folder_item_ranges.push(start..start + size);
        }
        let total_items = keys.len();

        // Independently compute each folder's own top position (a
        // heading slot, then `ceil(size / COLUMNS)` row slots), without
        // going through `layout_pieces`.
        let mut folder_tops = Vec::with_capacity(50);
        let mut cursor = 0.0f32;
        for range in &folder_item_ranges {
            folder_tops.push(cursor);
            let size = range.len();
            let rows_in_folder = size.div_ceil(COLUMNS);
            cursor += HEADING_SLOT + (rows_in_folder as f32) * ROW_SLOT;
        }
        let total_height = cursor;

        // A one-viewport-tall window positioned to land inside the 48th
        // folder (near the end of the 50), independently of any
        // `layout_pieces` call.
        let viewport_extent = 200.0;
        let scroll_offset = (total_height - viewport_extent - 5.0).max(0.0);
        let viewport = Viewport {
            scroll_offset,
            viewport_extent,
        };

        // Independent reference: for each item, compute its own row's
        // top/bottom from its folder's own top plus its row index
        // within that folder, and check intersection by hand.
        let mut expected_first: Option<usize> = None;
        let mut expected_last = 0usize;
        for (folder_i, range) in folder_item_ranges.iter().enumerate() {
            let folder_top = folder_tops[folder_i] + HEADING_SLOT;
            for (offset, item) in range.clone().enumerate() {
                let row_in_folder = offset / COLUMNS;
                let top = folder_top + (row_in_folder as f32) * ROW_SLOT;
                let bottom = top + ROW_SLOT;
                if bottom > scroll_offset && top < scroll_offset + viewport_extent {
                    if expected_first.is_none() {
                        expected_first = Some(item);
                    }
                    expected_last = item + 1;
                }
            }
        }
        let expected = expected_first.expect("the viewport must land on something")..expected_last;

        let actual = visible_item_range(&keys, COLUMNS, HEADING_SLOT, ROW_SLOT, viewport);
        assert_eq!(actual, expected);
        assert!(
            expected.end <= total_items,
            "sanity: the independent reference never runs past the real item count"
        );
    }
}
