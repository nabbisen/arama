//! T110 (handoff §6.4): the one piece of viewport math shared by every
//! scrollable list that uses `media_preview` - the gallery grid, the
//! media viewer's strip, and the *Similarity pairs* list. Each is a
//! grid of `columns` items per row (a 1-wide grid, for the strip and
//! the pairs list, is just `columns = 1`), laid out along one scroll
//! axis in rows of `row_extent` (a cell's own size plus the gap
//! between cells, along that axis).
//!
//! This module knows nothing about the gallery, the dialogs, iced's
//! `Scrollable` or any particular widget (module boundaries, handoff
//! §11) - only the numbers a caller already has from its own
//! `scrollable::Viewport` and its own geometry.

use std::ops::Range;

/// What a caller already knows about its own scrollable, along the
/// scroll axis (vertical for the gallery and the pairs list,
/// horizontal for the strip).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// How far the content has scrolled past its start.
    pub scroll_offset: f32,
    /// How much of the content is visible at once.
    pub viewport_extent: f32,
}

/// The item indices wanted right now: every item whose row overlaps
/// the viewport, extended by one viewport's worth on each side
/// (handoff §6.4: "plus one screen either side").
///
/// `row_extent` is one row's size along the scroll axis (a cell's own
/// size plus the gap between rows); `columns` is how many items sit in
/// one row (1 for a single-row list, such as the strip or the pairs
/// list); `total_items` is how many items exist in total, in display
/// order - the same order the caller draws them in.
pub fn wanted_item_range(
    viewport: Viewport,
    row_extent: f32,
    columns: usize,
    total_items: usize,
) -> Range<usize> {
    let columns = columns.max(1);
    if total_items == 0 || row_extent <= 0.0 {
        return 0..0;
    }

    let total_rows = total_items.div_ceil(columns);
    let prefetch = viewport.viewport_extent.max(0.0);
    let start_pos = (viewport.scroll_offset - prefetch).max(0.0);
    let end_pos = (viewport.scroll_offset + viewport.viewport_extent + prefetch).max(0.0);

    let first_row = ((start_pos / row_extent).floor() as usize).min(total_rows);
    let last_row = ((end_pos / row_extent).ceil() as usize).min(total_rows);

    let first_item = first_row.saturating_mul(columns).min(total_items);
    let last_item = last_row.saturating_mul(columns).min(total_items);
    first_item..last_item
}

#[cfg(test)]
mod tests;
