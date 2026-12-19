use std::path::PathBuf;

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
            } => self.move_current(mv, available_width, thumbnail_size),
            // T087 (handoff §6.2, §6.7): opening the item is an App-
            // level concern (the same dialog `ImageSelect` opens) -
            // `app/src/core/update/ui.rs`'s `handle_gallery_message`
            // reads `current_item_path()` for this; nothing to do here.
            Message::Activate => Task::none(),
        }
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
        focus(Self::CURRENT_ITEM_ID)
    }
}

#[cfg(test)]
mod tests;
