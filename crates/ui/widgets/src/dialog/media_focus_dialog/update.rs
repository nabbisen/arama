use iced::Task;

use super::MediaFocusDialog;
use super::message::Message;

impl MediaFocusDialog {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SimilarMediaReady(outcome) => {
                self.has_read_error = outcome.had_errors;
                self.nothing_indexed = outcome.nothing_indexed;
                self.ffmpeg_missing_with_videos = outcome.ffmpeg_missing_with_videos;
                self.similar_media = outcome.items;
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
                self.history_index -= 1;

                let cloned = self.clone();
                return Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
            }
            Message::HistoryNext => {
                self.history_index += 1;

                let cloned = self.clone();
                return Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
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
        }
        Task::none()
    }
}
