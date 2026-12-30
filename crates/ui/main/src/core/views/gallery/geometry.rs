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
//!
//! **Review 209 round 4 (R18).** This module used to also own the
//! heading-aware viewport-range math added in round 3 (R14):
//! `LayoutPiece`, `layout_pieces`, `visible_item_range`,
//! `wanted_item_range`. All four are gone - replaced, like the generic
//! `media_preview::visible_range` the strip and the pairs list used to
//! share, by each cell reporting itself in view with `iced::widget::
//! Sensor` (`gallery/update.rs`'s `reconcile`, `gallery/view.rs`'s
//! `render_cell`). `grid_geometry`/`visual_rows`/`move_up`/`move_down`
//! below predate that design entirely (T087) and are unrelated to it -
//! they answer "where does the arrow keys move to" and "how many
//! columns fit", never "what is on screen right now", so they stay.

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

#[cfg(test)]
mod tests;
