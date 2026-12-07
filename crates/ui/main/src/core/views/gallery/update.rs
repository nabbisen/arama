use std::path::PathBuf;

use iced::advanced::widget::operation::{self, Outcome, scrollable::AbsoluteOffset};
use iced::advanced::widget::{Id, Operation};
use iced::widget::operation::focus;
use iced::{Rectangle, Task, Vector};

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
                Task::none()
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

        Task::batch([
            focus(Self::CURRENT_ITEM_ID),
            iced::advanced::widget::operate(scroll_current_into_view()),
        ])
    }
}

/// T087 (handoff §14): after a move, the current item's control may
/// now be outside the scrollable's viewport. This reads the
/// scrollable's own viewport/content bounds and the current item's
/// bounds (both from the live tree, by id - the one place either is
/// read from) and, if the item is above or below the viewport, scrolls
/// just enough to bring it fully into view. A `Chain` ("Look" then
/// "Act"), the same shape `snora_interaction::zone_focus` uses - an
/// `Operation` cannot act on the scrollable and read the item's bounds
/// in the same pass, since nothing guarantees which one `operate()`
/// visits first.
fn scroll_current_into_view<T: Send + 'static>() -> impl Operation<T> {
    struct Look {
        viewport: Option<Rectangle>,
        translation: Vector,
        item_bounds: Option<Rectangle>,
    }

    impl<T> Operation<T> for Look {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
            operate(self);
        }

        fn scrollable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _content_bounds: Rectangle,
            translation: Vector,
            _state: &mut dyn operation::Scrollable,
        ) {
            if id.is_some_and(|id| *id == Id::from(Gallery::SCROLLABLE_ID)) {
                self.viewport = Some(bounds);
                self.translation = translation;
            }
        }

        fn focusable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _state: &mut dyn operation::Focusable,
        ) {
            if id.is_some_and(|id| *id == Id::from(Gallery::CURRENT_ITEM_ID)) {
                self.item_bounds = Some(bounds);
            }
        }

        fn finish(&self) -> Outcome<T> {
            Outcome::Chain(Box::new(Act {
                viewport: self.viewport,
                translation: self.translation,
                item_bounds: self.item_bounds,
            }))
        }
    }

    struct Act {
        viewport: Option<Rectangle>,
        translation: Vector,
        item_bounds: Option<Rectangle>,
    }

    impl<T> Operation<T> for Act {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
            operate(self);
        }

        fn scrollable(
            &mut self,
            id: Option<&Id>,
            _bounds: Rectangle,
            content_bounds: Rectangle,
            _translation: Vector,
            state: &mut dyn operation::Scrollable,
        ) {
            if !id.is_some_and(|id| *id == Id::from(Gallery::SCROLLABLE_ID)) {
                return;
            }
            let Some(viewport) = self.viewport else {
                return;
            };
            let Some(item) = self.item_bounds else {
                return;
            };

            let mut y = self.translation.y;
            if item.y < viewport.y {
                y -= viewport.y - item.y;
            } else if item.y + item.height > viewport.y + viewport.height {
                y += (item.y + item.height) - (viewport.y + viewport.height);
            }
            let max_y = (content_bounds.height - viewport.height).max(0.0);
            y = y.clamp(0.0, max_y);

            state.scroll_to(AbsoluteOffset {
                x: Some(self.translation.x),
                y: Some(y),
            });
        }

        fn finish(&self) -> Outcome<T> {
            Outcome::None
        }
    }

    Look {
        viewport: None,
        translation: Vector::new(0.0, 0.0),
        item_bounds: None,
    }
}

#[cfg(test)]
mod tests;
