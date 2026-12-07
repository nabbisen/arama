//! T087 (RFC 055 §3.2, handoff §6.3): the gallery's grid geometry, from
//! **one** function the view draws with and the arrow keys move by -
//! never two separate calculations of the column count.
//!
//! This keeps today's rule exactly (handoff §5: "No page-layout
//! change"): cells at the slider's own size, and the leftover space at
//! the end of each row. A later task (RFC 055, T097) may change this
//! function's body; it must not grow a second caller of its own math.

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

#[cfg(test)]
mod tests;
