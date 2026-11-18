use arama_i18n::t;
use iced::Element;
use iced::widget::{button, column, row, text};

use super::{FileSystemSettings, FsInfo, message::Message};

impl FileSystemSettings {
    pub fn view(&self) -> Element<'_, Message> {
        let fs_info = match &self.fs_info {
            FsInfo::Ready {
                available_gb,
                total_gb,
            } => row![
                text(format!("{:.1} GB", available_gb)),
                text("/"),
                text(format!("{:.1} GB", total_gb)),
            ],
            FsInfo::Unavailable { error } => row![text(error.clone())],
        };

        let button = button(text(t("settings.fs.cache_delete")))
            .style(arama_theme::danger)
            .on_press_maybe(if self.cache_exists {
                Some(Message::CacheDeleteRequested)
            } else {
                None
            });

        column![fs_info, button].into()
    }
}
