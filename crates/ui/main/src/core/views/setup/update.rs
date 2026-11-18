use iced::Task;

use crate::components::setup::downloader;

use super::{Setup, message::Message, refresh_disk_status};

impl Setup {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        // T089 (RFC 048 §4): every message this screen handles is a
        // point where disk space could plausibly have changed (most
        // directly, download progress) - refreshed here rather than in
        // `view()`, so a redraw between messages performs no new query.
        self.disk_status = refresh_disk_status();
        match message {
            Message::Download => self
                .downloader
                .update(downloader::message::Message::StartDownloads)
                .map(Message::DownloaderMessage),
            Message::Skip => {
                self.finished = true;
                Task::none()
            }
            Message::DownloaderMessage(message) => {
                if matches!(
                    message,
                    downloader::message::Message::ExternalFfmpegRequested
                ) {
                    return Task::done(Message::FfmpegRecheckRequested);
                }
                if matches!(
                    message,
                    downloader::message::Message::FfmpegDirectorySelectRequested
                ) {
                    return Task::done(Message::FfmpegSelectRequested);
                }
                let download_progress = matches!(
                    message,
                    downloader::message::Message::AiModelProgressUpdated(_, _)
                );
                let task = self
                    .downloader
                    .update(message)
                    .map(Message::DownloaderMessage);
                self.ready = self.downloader.requirements_ready();
                if download_progress && self.ready {
                    self.finished = true;
                }
                task
            }
            Message::FfmpegRecheckRequested => Task::none(),
            Message::FfmpegSelectRequested => Task::none(),
        }
    }
}
