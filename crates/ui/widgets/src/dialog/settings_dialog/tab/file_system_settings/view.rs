use arama_i18n::t;
use iced::Element;
use iced::widget::{column, row, text};

use super::{
    CacheActivityBlocker, FileSystemSettings, FsInfo, cache_delete_disabled_reason,
    message::Message,
};

impl FileSystemSettings {
    /// `blocker` is supplied by the caller (`App`) every frame, derived
    /// from its one `CacheActivity` state - `None` means `Idle` (T100,
    /// handoff §11; this tab never stores its own copy of it).
    pub fn view(&self, blocker: Option<CacheActivityBlocker>) -> Element<'_, Message> {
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

        let button = snora::design::control(
            &arama_theme::tokens(),
            text(t("settings.fs.cache_delete")),
            arama_theme::direction(),
        )
        .id(Self::CACHE_DELETE_BUTTON_ID)
        .style(arama_theme::danger)
        .on_press_maybe(if self.cache_delete_enabled(blocker) {
            Some(Message::CacheDeleteRequested)
        } else {
            None
        });

        // T100 (handoff §6.5): the reason shown under the disabled
        // button - no layout change, the existing secondary-text style
        // used everywhere else in this tab (handoff §5).
        let disabled_reason: Element<'_, Message> = match cache_delete_disabled_reason(blocker) {
            Some(reason) => text(reason).style(text::secondary).into(),
            None => text("").into(),
        };

        column![fs_info, button, disabled_reason].into()
    }
}
