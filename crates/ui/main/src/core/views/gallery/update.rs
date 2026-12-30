use std::path::PathBuf;

use arama_ui_widgets::media_preview::{self, visible_item_range, wanted_item_range};
use iced::Task;
use iced::widget::operation::focus;

use crate::components::gallery::image_cell;

use super::{
    Gallery, SPACING,
    geometry::{grid_geometry, move_down, move_up, visual_rows},
    message::{Message, Move},
};

impl Gallery {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ImageCellMessage(image_cell::message::Message::SelectCurrent(path)) => {
                self.current = Some(path.to_string_lossy().to_string());
                Task::none()
            }
            Message::ImageCellMessage(_) => Task::none(),
            Message::CursorExit => Task::none(),
            Message::FilterChanged(s) => {
                self.filter = s;
                self.reconcile_current();
                Task::none()
            }
            Message::FilterClear => {
                self.filter.clear();
                self.reconcile_current();
                // T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`,
                // handoff §6.2): the ✕ disables itself once the filter
                // is empty (`view.rs`'s `on_press_maybe(filter_active
                // .then_some(..))`), so it is a replacement, not a
                // disclosure - focus its successor, the filter field
                // itself, explicitly, in this same `update`.
                focus(Self::FILTER_INPUT_ID)
            }
            Message::Move {
                mv,
                available_width,
                thumbnail_size,
                window_scale_factor,
            } => self.move_current(mv, available_width, thumbnail_size, window_scale_factor),
            // T087 (handoff §6.2, §6.7): opening the item is an App-
            // level concern (the same dialog `ImageSelect` opens) -
            // `app/src/core/update/ui.rs`'s `handle_gallery_message`
            // reads `current_item_path()` for this; nothing to do here.
            Message::Activate => Task::none(),
            // T110 (handoff §6.4, R9): a real scroll - the normal path
            // that keeps what is wanted matching what is actually on
            // screen.
            Message::Scrolled {
                viewport,
                thumbnail_size,
                window_scale_factor,
            } => {
                self.last_viewport = Some(media_preview::Viewport {
                    scroll_offset: viewport.absolute_offset().y,
                    viewport_extent: viewport.bounds().height,
                });
                self.request_wanted_previews(
                    viewport.bounds().width,
                    thumbnail_size,
                    window_scale_factor,
                )
            }
            Message::PreviewResult(result) => {
                self.preview_store.apply_result(result);
                Task::none()
            }
        }
    }

    /// T110 (handoff §6.4, R9): asks `self.preview_store` for previews
    /// of every cell on screen right now plus the margin around it
    /// (`visible_item_range`/`wanted_item_range`, `self.last_viewport`),
    /// and for the current item's cell even if it falls outside that -
    /// handoff §6.4's "a programmatic scroll... counts too". Shared by
    /// a real scroll (`Message::Scrolled`) and a keyboard move
    /// (`move_current`, below), so there is one place this union
    /// happens, not two.
    ///
    /// **Known approximation** (flagged for the architect in this
    /// round's review-request package, not silently decided): the
    /// gallery draws **one grid per folder** (`geometry::visual_rows`),
    /// with a folder heading and a possibly-short last row between
    /// folders - `visible_item_range`/`wanted_item_range` assume one
    /// uniform grid with no such breaks. Near a folder boundary this
    /// can ask for a few items that are not quite exactly on screen, or
    /// miss a few that are, by at most one folder's own header height
    /// and short last row - the one-screen-either-side margin (handoff
    /// §6.4) absorbs most of that in practice. A pixel-exact version
    /// would need to walk `visual_rows`' own row heights (including
    /// each heading's measured text height) to convert a scroll offset
    /// into a row index, which this round does not attempt.
    fn request_wanted_previews(
        &mut self,
        available_width: f32,
        thumbnail_size: u16,
        window_scale_factor: f32,
    ) -> Task<Message> {
        let entries = self.visible_entries();
        if entries.is_empty() {
            return Task::none();
        }

        let geometry = grid_geometry(available_width, thumbnail_size, SPACING);
        let row_extent = (thumbnail_size + SPACING) as f32;
        let total_items = entries.len();

        let (visible_range, wanted_range) = match self.last_viewport {
            Some(viewport) => (
                visible_item_range(viewport, row_extent, geometry.columns, total_items),
                wanted_item_range(viewport, row_extent, geometry.columns, total_items),
            ),
            // Before the first scroll (handoff §6.4: "its size before
            // the first scroll"): nothing is known to be on screen yet
            // except the current item, unioned in below - an empty
            // range here is honest, not a guess at one.
            None => (0..0, 0..0),
        };

        let decode_path_at = |index: usize| PathBuf::from(entries[index].2);

        let mut visible_paths: Vec<PathBuf> = visible_range.clone().map(decode_path_at).collect();
        let mut margin_paths: Vec<PathBuf> = Vec::new();
        // Nearest-first on each side of the visible range (handoff
        // §6.4: "in display order, nearest first").
        for index in (wanted_range.start..visible_range.start).rev() {
            margin_paths.push(decode_path_at(index));
        }
        for index in visible_range.end..wanted_range.end {
            margin_paths.push(decode_path_at(index));
        }

        if let Some(current) = self
            .current
            .as_ref()
            .and_then(|current| entries.iter().find(|(_, path, _)| *path == current))
            .map(|(_, _, thumbnail)| PathBuf::from(*thumbnail))
            && !visible_paths.contains(&current)
        {
            visible_paths.push(current);
        }

        let side_px = media_preview::side_px(u32::from(thumbnail_size), window_scale_factor);
        self.preview_store.sync_wanted(
            &visible_paths,
            &margin_paths,
            media_preview::Fit::Cover { side_px },
            Message::PreviewResult,
        )
    }

    /// Reset the filename filter. Called when the selected directory changes.
    pub fn clear_filter(&mut self) {
        self.filter.clear();
        self.reconcile_current();
    }

    /// T087 (RFC 054 §3.5, handoff §6.2, §6.3): moves `current` by one
    /// of the six directions, clamped at the ends (never wrapping -
    /// handoff §10), then asks the current item's control to take
    /// focus again and scrolls it into view.
    ///
    /// T087 rework (review 202 R1): ↑/↓ move through [`visual_rows`],
    /// the same row model `view.rs`'s `columns_in_rows` draws from -
    /// never a flat `± columns` over `entries`, which lands on the
    /// wrong item whenever a folder's row is not full. ← and → stay a
    /// flat move over `entries` (reading order across every folder,
    /// unaffected by row boundaries - handoff §6.2).
    fn move_current(
        &mut self,
        mv: Move,
        available_width: f32,
        thumbnail_size: u16,
        window_scale_factor: f32,
    ) -> Task<Message> {
        let entries = self.visible_entries();
        if entries.is_empty() {
            return Task::none();
        }

        let geometry = grid_geometry(available_width, thumbnail_size, SPACING);
        let current_index = self
            .current
            .as_ref()
            .and_then(|current| entries.iter().position(|(_, path, _)| *path == current))
            .unwrap_or(0);
        let last = entries.len() - 1;

        let new_index = match mv {
            Move::Left => current_index.saturating_sub(1),
            Move::Right => (current_index + 1).min(last),
            Move::Up | Move::Down => {
                let dirs: Vec<&PathBuf> = entries.iter().map(|(dir, _, _)| *dir).collect();
                let rows = visual_rows(&dirs, geometry.columns);
                if mv == Move::Up {
                    move_up(&rows, current_index)
                } else {
                    move_down(&rows, current_index)
                }
            }
            Move::Home => 0,
            Move::End => last,
        };

        self.current = Some(entries[new_index].1.clone());

        // T101 (snora 0.69 §6.8; 0.69 guide §3, "Delete any scrolling
        // of your own that did this"): this used to also run a hand-
        // built `Look`/`Act` operation chain
        // (`scroll_current_into_view`, handoff T087 §14) to scroll the
        // gallery's own scrollable when the newly-current item's
        // control fell outside it. From 0.69, snora's own
        // `snora_interaction::into_view` does this for any focus moved
        // without the pointer - `focus(Self::CURRENT_ITEM_ID)` below
        // included - by walking the whole tree `Inert` wraps
        // (`app/src/core/view.rs`'s skeleton) for any `Scrollable`,
        // generically, not only a scrollable snora itself built. Proven
        // in arama's own build, not inferred from the guide alone
        // (handoff §10): `app/src/core/tests/
        // gallery_current_item_scroll.rs` moves `current` to the last
        // of 40 items in a short window, applies the same focus
        // operation this `Task` carries, and finds it scrolled fully
        // into view after one redraw with no code of arama's own doing
        // it.
        //
        // T110 (handoff §6.4, R9): this scroll is programmatic, not a
        // real `on_scroll` - "the current item's cell gets its preview"
        // is `request_wanted_previews`'s own union of `self.current`,
        // run here explicitly because snora's `into_view` does not fire
        // `on_scroll` at all (confirmed in round 1 by reading
        // `iced_widget::scrollable`'s source), so nothing else would
        // ask for this item's preview if it lands outside the last
        // known viewport.
        let preview_task =
            self.request_wanted_previews(available_width, thumbnail_size, window_scale_factor);
        Task::batch([focus(Self::CURRENT_ITEM_ID), preview_task])
    }
}

#[cfg(test)]
mod tests;
