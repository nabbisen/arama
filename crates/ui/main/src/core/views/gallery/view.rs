use std::path::PathBuf;

use arama_i18n::t;
use arama_ui_widgets::media_preview;
use iced::Length::Fill;
use iced::widget::{Responsive, column, container, mouse_area, row, scrollable, text, text_input};
use iced::{Element, Size};

use crate::components::gallery::image_cell::ImageCell;

use super::{
    Gallery, SPACING, filename_matches,
    geometry::{grid_geometry, visual_rows},
    message::Message,
};

impl Gallery {
    pub fn view(&self, thumbnail_size: u16, window_scale_factor: f32) -> Element<'_, Message> {
        // ── Filter row ────────────────────────────────────────────────
        let total_files: usize = self
            .dir_path_thumbnail_path_map
            .values()
            .map(|m| m.len())
            .sum();

        let filter_active = !self.filter.is_empty();
        let matching: usize = if filter_active {
            let lc = self.filter.to_lowercase();
            self.dir_path_thumbnail_path_map
                .values()
                .flat_map(|m| m.keys())
                .filter(|p| filename_matches(p, &lc))
                .count()
        } else {
            total_files
        };

        let filter_row = row![
            text_input(&t("gallery.filter.placeholder"), &self.filter)
                .id(Self::FILTER_INPUT_ID)
                .on_input(move |filter| Message::FilterChanged {
                    filter,
                    window_scale_factor,
                }),
            snora::design::control(
                &arama_theme::tokens(),
                text(t("gallery.filter.clear")),
                arama_theme::direction(),
            )
            // T102 §6.11: a mark alone (the ✕ glyph, no words).
            .mark_alone()
            .style(arama_theme::primary)
            .on_press_maybe(filter_active.then_some(Message::FilterClear {
                window_scale_factor,
            })),
            text(if filter_active {
                format!(
                    "{} {} {}",
                    matching,
                    t("gallery.filter.count_of"),
                    total_files
                )
            } else {
                String::new()
            })
            .style(text::secondary),
        ]
        .spacing(8);

        // ── Thumbnail grid ────────────────────────────────────────────
        // T087 (handoff §6.3): `GRID_WIDTH_SENSOR_ID` names exactly the
        // container `Responsive` measures - the width inside the
        // scrollable, scrollbar already subtracted. The arrow-key math
        // (`update.rs`) reads this same width, by this same id, through
        // an `Operation` - never a second measurement of its own.
        //
        // T087 rework (review 202 R1): no separate `filter` snapshot is
        // captured here any more - `grid`/`columns_in_rows` now read
        // `self.visible_entries()` directly (which already applies
        // `self.filter`), the same single source the arrow math reads,
        // rather than a second, parallel filtering of
        // `dir_path_thumbnail_path_map`.
        let grid = container(Responsive::new(move |size| {
            self.grid(size, thumbnail_size, window_scale_factor)
                .unwrap_or_else(|| text(t("gallery.empty")).into())
        }))
        .id(Self::GRID_WIDTH_SENSOR_ID);

        // Review 203 R7: the grid used to sit flush against the
        // scrollable on every side, leaving no room outside an edge
        // cell (bottom of the last row, left of the first column, top
        // of the first row at scroll-zero, right of the last column
        // when the grid fills the width) for that cell's own focus
        // ring - snora's `into_view` already expands the area it
        // scrolls into view by the ring's reach
        // (`snora-interaction-0.69.0/src/into_view.rs:217`,
        // `.expand(focused.reach)`), but it cannot scroll past the end
        // of the content, so a ring with nowhere to go there was simply
        // clipped. This inset gives every edge that room, read from the
        // live tokens (not a literal) so it follows whatever preset is
        // active, and is wrapped **outside** the `GRID_WIDTH_SENSOR_ID`
        // container so the width `find_focused_collection` reads for
        // the arrow-key math already excludes it - nothing else about
        // the geometry changes.
        let ring_reach = arama_theme::tokens().focus.ring_offset;
        let grid_with_ring_room = container(grid).padding(ring_reach);

        // T110 (review 209 round 4, R18): no `on_scroll` here any more -
        // each cell reports itself in and out of view with its own
        // `iced::widget::Sensor` (`render_cell`, below), which fires
        // for a cell within this scrollable's viewport whether or not
        // anything has ever scrolled (`iced_widget-0.14.2/src/
        // sensor.rs`: it checks the real viewport on every redraw).
        let content = mouse_area(
            scrollable(container(grid_with_ring_room).center_x(Fill).center_y(Fill))
                .id(Self::SCROLLABLE_ID),
        )
        .on_exit(Message::CursorExit);

        column![filter_row, content].spacing(8).into()
    }

    fn grid(
        &self,
        responsive_size: Size,
        thumbnail_size: u16,
        window_scale_factor: f32,
    ) -> Option<Element<'_, Message>> {
        // T087 (handoff §6.3): the view's own column count comes from
        // `grid_geometry`, the one function the arrow keys also call -
        // never a second calculation (handoff §10).
        let geometry = grid_geometry(responsive_size.width, thumbnail_size, SPACING);
        self.columns_in_rows(
            geometry.columns,
            geometry.cell_width as u32,
            window_scale_factor,
        )
    }

    /// T087 rework (review 202 R1): draws from [`visual_rows`] - the
    /// **same** row model `update.rs`'s `move_current` moves through -
    /// over `self.visible_entries()`, the same flat, already-filtered
    /// sequence the arrow math reads. No second chunking of the
    /// entries, and no second filtering of `dir_path_thumbnail_path_map`,
    /// happens here any more: a folder heading is drawn exactly once,
    /// right before that folder's first row (found by comparing each
    /// row's own folder to the previous row's).
    fn columns_in_rows(
        &self,
        num_of_columns_in_row: usize,
        thumbnail_size: u32,
        window_scale_factor: f32,
    ) -> Option<Element<'_, Message>> {
        let entries = self.visible_entries();
        if entries.is_empty() {
            return None;
        }

        let dirs: Vec<&PathBuf> = entries.iter().map(|(dir, _, _)| *dir).collect();
        let rows = visual_rows(&dirs, num_of_columns_in_row);

        let mut content: Vec<Element<'_, Message>> = Vec::new();
        let mut last_dir: Option<&PathBuf> = None;
        for row_indices in rows {
            // `row_indices` is never empty: `visual_rows` never emits
            // an empty row.
            let dir = entries[row_indices[0]].0;
            if last_dir != Some(dir) {
                content.push(text(dir.to_string_lossy().to_string()).into());
                last_dir = Some(dir);
            }

            let cells = row_indices
                .iter()
                .map(|&i| {
                    let (_, path, thumbnail_path) = entries[i];
                    self.render_cell(path, thumbnail_path, thumbnail_size, window_scale_factor)
                })
                .collect::<Vec<_>>();
            content.push(row(cells).spacing(SPACING as u32).into());
        }

        Some(column(content).spacing(SPACING as u32).into())
    }

    /// T087 (RFC 054 §3.5, handoff §6.2, §10): **only the current
    /// item** is wrapped in one `snora::design::control`, with
    /// `CURRENT_ITEM_ID` - never one control per cell, whatever the
    /// library's size. Its own `on_press` is `Activate` (Enter opens
    /// the current item, the same as a double click) - safe only
    /// because `ImageCell::view`'s inner `mouse_area` captures a single
    /// pointer click first with its own `on_release` (`SelectCurrent`),
    /// so `Activate` is reached by Enter and Space in practice, not by
    /// a click (see that module's doc comment).
    ///
    /// T110 (review 209 round 4, R18): every cell - current or not - is
    /// wrapped in `media_preview::tracked`, keyed by `thumbnail_path`
    /// (the same path `self.preview_store` is keyed by), so a position
    /// whose file changes (a filter change, most commonly) re-arms
    /// rather than staying "shown" for the file that used to be there.
    /// This wrapping happens before the current-item's own
    /// `snora::design::control`, so it applies uniformly whether or not
    /// this cell happens to be current right now.
    fn render_cell<'a>(
        &self,
        path: &String,
        thumbnail_path: &String,
        thumbnail_size: u32,
        window_scale_factor: f32,
    ) -> Element<'a, Message> {
        // T110 (handoff §6.1, §6.5, R9): whatever this store already
        // holds for `thumbnail_path` - `Loading` for a cell never asked
        // for yet, which the sensors below are what actually request.
        let preview = self
            .preview_store
            .preview(std::path::Path::new(thumbnail_path));
        let cell = ImageCell::new(path, preview, thumbnail_size)
            .view()
            .map(Message::ImageCellMessage);

        let decode_path = PathBuf::from(thumbnail_path);
        let tracked = media_preview::tracked(
            cell,
            decode_path,
            move |path| Message::CellNear(path, window_scale_factor),
            Message::CellFar(PathBuf::from(thumbnail_path.clone()), window_scale_factor),
            move |path, size| Message::CellInView(path, size, window_scale_factor),
            Message::CellOutOfView(PathBuf::from(thumbnail_path.clone()), window_scale_factor),
            move |path, size| Message::CellResized(path, size, window_scale_factor),
        );

        if self.current.as_deref() == Some(path.as_str()) {
            // `.padding(0)`: the control's default padding ([5, 10],
            // `button`'s own) would grow the cell past the slider's
            // size, which §5/§10 forbid ("no page-layout change", "no
            // second calculation of the grid's columns" - a padded cell
            // would silently disagree with `grid_geometry`'s own
            // `cell_width`).
            snora::design::control(&arama_theme::tokens(), tracked, arama_theme::direction())
                .id(iced::widget::Id::from(Self::CURRENT_ITEM_ID))
                .on_press(Message::Activate)
                // T102 §6.11: a wrapper that must keep its content's
                // size - only the current cell is wrapped, so with room
                // for the slash it would be 44px wider than its
                // neighbours and the grid would jump each time the
                // current item moves. Never disabled (always carries
                // `on_press` above), so no slash is ever drawn across
                // it either way. `.padding(0)` stays 0 (§6.11): the
                // control's default padding would itself grow the cell
                // past `grid_geometry`'s own `cell_width` (see the
                // comment above).
                .mark_alone()
                .padding(0)
                .into()
        } else {
            tracked
        }
    }
}

#[cfg(test)]
mod tests;
