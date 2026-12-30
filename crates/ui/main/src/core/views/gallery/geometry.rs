//! T087 (RFC 055 §3.2, handoff §6.3): the gallery's grid geometry, from
//! **one** function the view draws with and the arrow keys move by -
//! never two separate calculations of the column count.
//!
//! This keeps today's rule exactly (handoff §5: "No page-layout
//! change"): cells at the slider's own size, and the leftover space at
//! the end of each row. A later task (RFC 055, T097) may change this
//! function's body; it must not grow a second caller of its own math.
//!
//! T087 rework (review 202 R1): `grid_geometry` alone is not enough -
//! the gallery draws **one grid per folder**, a new row starting at
//! each folder heading, not one flat grid across every folder. This
//! module also owns `visual_rows` (the one function that turns the
//! column count and the entries' own folders into that row layout) and
//! `move_up`/`move_down` (the one place that moves through it) -
//! so the view and the arrow keys share one row model exactly as they
//! already share one column count.

/// The grid's layout, for a given available width, thumbnail size and
/// gap: how many columns fit, and how wide each cell is drawn.
///
/// `cell_width` is always `thumbnail_size` today (RFC 055 is not yet
/// adopted - handoff §5), carried as its own field rather than assumed
/// at each call site, so a later RFC 055 change to how a cell is sized
/// has one place to change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridGeometry {
    /// How many columns fit in the available width. Always at least 1:
    /// a single column never disappears just because the window is
    /// narrower than one thumbnail.
    pub columns: usize,
    /// The width a single cell is drawn at.
    pub cell_width: u16,
}

/// Computes the grid's geometry from the width the grid's own content
/// gets (inside the scrollable, scrollbar already subtracted - handoff
/// §6.3), the thumbnail size (the slider's value) and the gap between
/// cells.
///
/// Both the view (`gallery/view.rs`'s `grid`) and the arrow-key math
/// (`gallery/update.rs`'s row move) call this one function; neither
/// computes `columns` on its own.
pub fn grid_geometry(available_width: f32, thumbnail_size: u16, gap: u16) -> GridGeometry {
    let item_width = (thumbnail_size + gap) as f32;
    let columns = if item_width <= 0.0 {
        1
    } else {
        ((available_width / item_width).floor() as usize).max(1)
    };
    GridGeometry {
        columns,
        cell_width: thumbnail_size,
    }
}

/// T087 rework (review 202 R1): the grid's **visual rows**, exactly as
/// `view.rs`'s `columns_in_rows` draws them - the gallery is **one grid
/// per folder**, under the folder's own heading, not one flat grid
/// across every folder. A new row starts both every `columns` entries
/// *and* whenever `group_key` (the entry's folder) changes from the
/// previous entry, so a folder's last row, even when it is not full,
/// never continues into the next folder's first row.
///
/// `group_keys` is one key per entry, in the exact order
/// `Gallery::visible_entries()` returns them (folder by folder, each
/// folder's own files in map order) - typically each entry's own `dir`.
/// Each returned row is a list of **indices into that same slice**, so
/// `rows[r][c]` names the entry drawn at row `r`, column `c`.
///
/// This is the **one** function that decides where a row boundary
/// falls. `view.rs`'s `columns_in_rows` draws from it, and
/// `update.rs`'s `move_current` (through [`move_up`] / [`move_down`])
/// moves through it - never a second chunking of the entries anywhere
/// (handoff §10).
pub(crate) fn visual_rows<K: PartialEq>(group_keys: &[K], columns: usize) -> Vec<Vec<usize>> {
    let columns = columns.max(1);
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut index = 0;
    while index < group_keys.len() {
        let group_key = &group_keys[index];
        let mut row = Vec::new();
        while index < group_keys.len() && &group_keys[index] == group_key && row.len() < columns {
            row.push(index);
            index += 1;
        }
        rows.push(row);
    }
    rows
}

/// Finds `index`'s own row and column within `rows` (as built by
/// [`visual_rows`]). `None` only if `index` is not in `rows` at all,
/// which should not happen for a `current_index` drawn from the same
/// entries `rows` was built from.
fn locate(rows: &[Vec<usize>], index: usize) -> Option<(usize, usize)> {
    rows.iter().enumerate().find_map(|(row_i, row)| {
        row.iter()
            .position(|&i| i == index)
            .map(|col_i| (row_i, col_i))
    })
}

/// T087 rework (review 202 R1): ↑ within the row model `rows` - the
/// same column in the previous row, or that row's last item if it is
/// shorter (a folder's short last row). **The first row does nothing**
/// (handoff §10: "clamped... never wrapping" - the current item stays,
/// it does not jump sideways within its own row, which is the bug this
/// rework fixes).
pub(crate) fn move_up(rows: &[Vec<usize>], current_index: usize) -> usize {
    match locate(rows, current_index) {
        Some((row_i, col_i)) if row_i > 0 => {
            let previous_row = &rows[row_i - 1];
            previous_row[col_i.min(previous_row.len() - 1)]
        }
        _ => current_index,
    }
}

/// T087 rework (review 202 R1): ↓ within the row model `rows` - the
/// mirror of [`move_up`]. **The last row does nothing.**
pub(crate) fn move_down(rows: &[Vec<usize>], current_index: usize) -> usize {
    match locate(rows, current_index) {
        Some((row_i, col_i)) if row_i + 1 < rows.len() => {
            let next_row = &rows[row_i + 1];
            next_row[col_i.min(next_row.len() - 1)]
        }
        _ => current_index,
    }
}

/// T110 (review 209 round 3, R14): one piece of the gallery's drawn
/// content, top to bottom, in the exact order `view.rs`'s
/// `columns_in_rows` builds its `column![...]` from - either a folder
/// heading (drawn once per folder, before that folder's own first row)
/// or one row of cells. `Row` carries the **contiguous** range of
/// original item indices that row draws - always contiguous, since
/// [`visual_rows`] only ever pushes indices in increasing order onto a
/// row before starting the next one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LayoutPiece {
    Heading,
    Row(std::ops::Range<usize>),
}

/// T110 (R14): [`visual_rows`]'s own row grouping, re-expressed as the
/// flat, top-to-bottom sequence of pieces `view.rs` actually draws -
/// a heading inserted exactly where `columns_in_rows` inserts one (its
/// own `last_dir != Some(dir)` check, reproduced here against the same
/// `group_keys` and the same `rows`, not computed a second, different
/// way). This is the **one** place that turns the row model into the
/// sequence [`visible_item_range`]/[`wanted_item_range`] walk - no
/// second grouping of folders happens anywhere else.
pub(crate) fn layout_pieces<K: PartialEq>(group_keys: &[K], columns: usize) -> Vec<LayoutPiece> {
    let rows = visual_rows(group_keys, columns);
    let mut pieces = Vec::with_capacity(rows.len() * 2);
    let mut last_key: Option<&K> = None;
    for row in &rows {
        // `visual_rows` never emits an empty row.
        let first = row[0];
        if last_key != Some(&group_keys[first]) {
            pieces.push(LayoutPiece::Heading);
            last_key = Some(&group_keys[first]);
        }
        let last = *row.last().expect("visual_rows never emits an empty row");
        pieces.push(LayoutPiece::Row(first..last + 1));
    }
    pieces
}

/// T110 (R14): the item indices whose row's own drawn position
/// intersects `[viewport.scroll_offset - prefetch, viewport.
/// scroll_offset + viewport.viewport_extent + prefetch)`, walking
/// [`layout_pieces`] with each piece's own slot height - `heading_slot`
/// for a heading, `row_slot` for an item row - rather than assuming one
/// uniform grid the way `media_preview::visible_range`'s generic
/// functions do (handoff §6.4's own approximation, accepted for the
/// strip and the pairs list, which draw no headings at all; review 209
/// round 3, R14, for why the gallery needs its own exact version: the
/// positional error of the uniform-grid approximation grows with every
/// folder above the viewport, so near the bottom of a deep tree with
/// hundreds of folders the computed range can land more than a screen
/// away from what is actually drawn).
///
/// Each slot is expected to already include its own trailing gap (the
/// `column![...].spacing(SPACING)` gap after that piece, before the
/// next one) - `row_slot` is `thumbnail_size + SPACING`, the same
/// convention `update.rs`'s old uniform-grid `row_extent` already used;
/// `heading_slot` is the folder-heading text's own measured line height
/// plus `SPACING`, read fresh from the current theme/text-scale by the
/// caller (`update.rs`) so this function itself stays free of any
/// theme dependency (module boundaries, handoff §11).
///
/// Returns `0..0` only when `group_keys` is empty or the viewport
/// (after the margin) does not overlap any row at all - the latter
/// should not happen in practice (`viewport.viewport_extent` is always
/// at least the real scroll area's own height), but is handled rather
/// than panicking.
fn item_range_with_prefetch<K: PartialEq>(
    group_keys: &[K],
    columns: usize,
    heading_slot: f32,
    row_slot: f32,
    viewport: arama_ui_widgets::media_preview::Viewport,
    prefetch: f32,
) -> std::ops::Range<usize> {
    if group_keys.is_empty() {
        return 0..0;
    }
    let prefetch = prefetch.max(0.0);
    let start_pos = (viewport.scroll_offset - prefetch).max(0.0);
    let end_pos = viewport.scroll_offset + viewport.viewport_extent + prefetch;

    let pieces = layout_pieces(group_keys, columns);
    let mut cursor = 0.0f32;
    let mut found: Option<std::ops::Range<usize>> = None;
    for piece in &pieces {
        let height = match piece {
            LayoutPiece::Heading => heading_slot.max(0.0),
            LayoutPiece::Row(_) => row_slot.max(0.0),
        };
        let top = cursor;
        let bottom = cursor + height;
        if let LayoutPiece::Row(range) = piece
            && bottom > start_pos
            && top < end_pos
        {
            found = Some(match found {
                None => range.clone(),
                Some(found) => found.start.min(range.start)..found.end.max(range.end),
            });
        }
        cursor = bottom;
    }
    found.unwrap_or(0..0)
}

/// T110 (R14): the strictly on-screen items right now - no prefetch
/// margin. The subset of [`wanted_item_range`] `PreviewStore::
/// sync_wanted`'s eviction rule must never touch (review 209, R3).
pub(crate) fn visible_item_range<K: PartialEq>(
    group_keys: &[K],
    columns: usize,
    heading_slot: f32,
    row_slot: f32,
    viewport: arama_ui_widgets::media_preview::Viewport,
) -> std::ops::Range<usize> {
    item_range_with_prefetch(group_keys, columns, heading_slot, row_slot, viewport, 0.0)
}

/// T110 (R14): [`visible_item_range`] extended by one viewport's worth
/// on each side (handoff §6.4: "plus one screen either side").
pub(crate) fn wanted_item_range<K: PartialEq>(
    group_keys: &[K],
    columns: usize,
    heading_slot: f32,
    row_slot: f32,
    viewport: arama_ui_widgets::media_preview::Viewport,
) -> std::ops::Range<usize> {
    let prefetch = viewport.viewport_extent.max(0.0);
    item_range_with_prefetch(
        group_keys,
        columns,
        heading_slot,
        row_slot,
        viewport,
        prefetch,
    )
}

#[cfg(test)]
mod tests;
