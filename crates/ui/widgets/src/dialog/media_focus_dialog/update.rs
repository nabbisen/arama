use iced::Task;
use iced::widget::operation::focus;

use super::MediaFocusDialog;
use super::message::{Message, Move};

impl MediaFocusDialog {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SimilarMediaReady(outcome) => {
                self.has_read_error = outcome.had_errors;
                self.nothing_indexed = outcome.nothing_indexed;
                self.ffmpeg_missing_with_videos = outcome.ffmpeg_missing_with_videos;
                self.similar_media = outcome.items;
                // T087 (handoff §6.4): "focus starts on the current item
                // [of the strip], or on Close if the strip is empty" -
                // the empty half is already true (Close was focused on
                // open); this is the moment a non-empty strip actually
                // arrives (here, and after every re-fetch below).
                self.current_strip_index = (!self.similar_media.is_empty()).then_some(0);
                if self.current_strip_index.is_some() {
                    return focus(Self::CURRENT_STRIP_ITEM_ID);
                }
            }
            Message::SimilarMediaItemDoubleClicked(path) => {
                self.history.push(path.clone());
                self.history_index = self.history.len() - 1;
                self.hovered_media_item_path_str = None;
                self.similar_media = vec![];

                let cloned = self.clone();
                return Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
            }
            Message::HistoryPrevious => {
                // T105 rework (review 206 R3): the pressed index, before
                // the move - whether ← disables *itself* (a replacement,
                // reaching the new index `0`) is a property of this
                // transition, not of the new state alone (which cannot
                // tell "reached 0 just now" from "was already 0").
                let pressed_index = self.history_index;
                self.history_index -= 1;

                let cloned = self.clone();
                let refetch = Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
                if pressed_index == 1 {
                    // The new index is 0: ← just disabled itself -
                    // focus → instead, in this same update.
                    return Task::batch([focus(Self::HISTORY_NEXT_ID), refetch]);
                }
                return refetch;
            }
            Message::HistoryNext => {
                let pressed_index = self.history_index;
                self.history_index += 1;

                let cloned = self.clone();
                let refetch = Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
                if pressed_index + 2 == self.history.len() {
                    // The new index is `len - 1`: → just disabled
                    // itself - focus ← instead, in this same update.
                    return Task::batch([focus(Self::HISTORY_PREVIOUS_ID), refetch]);
                }
                return refetch;
            }
            Message::OpenWithDefault => {
                let path = self.history[self.history_index].clone();
                let _ = file_handle::FileHandle::open_with_default(&path);
            }
            Message::FileManagerShow => {
                let path = self.history[self.history_index].clone();
                let _ = file_handle::FileHandle::show(&path);
            }
            Message::CacheLookupStrategyChanged(x) => {
                self.cache_lookup_strategy = x;

                let cloned = self.clone();
                return Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
            }
            Message::MediaItemEnter(path_str) => self.hovered_media_item_path_str = Some(path_str),
            Message::MediaItemExit => self.hovered_media_item_path_str = None,
            Message::ViewSizeToggle => self.actual_size = !self.actual_size,
            Message::CloseClick => (),
            Message::CacheLookupSelectOpenChanged(open) => self.cache_lookup_select_open = open,
            Message::SelectCurrentItem(index) => self.current_strip_index = Some(index),
            Message::Move(mv) => {
                let len = self.similar_media.len();
                if len == 0 {
                    return Task::none();
                }
                let current = self.current_strip_index.unwrap_or(0);
                let new_index = match mv {
                    Move::Left => current.saturating_sub(1),
                    Move::Right => (current + 1).min(len - 1),
                };
                self.current_strip_index = Some(new_index);
                return focus(Self::CURRENT_STRIP_ITEM_ID);
            }
            // Opening the item is the caller's concern (the same as
            // `SimilarMediaItemDoubleClicked`, which `App::handle_
            // media_focus_dialog_message` does not even intercept today -
            // it reaches `self.update` and is handled right above).
            // `Activate` carries no path of its own; the caller reads
            // `current_strip_item_path()` and dispatches the same
            // `SimilarMediaItemDoubleClicked` this arm already handles.
            Message::Activate => (),
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests;
