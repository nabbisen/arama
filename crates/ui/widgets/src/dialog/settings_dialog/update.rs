use iced::Task;

use crate::dialog::settings_dialog::tab::general_settings;

use super::{SettingsDialog, message::Message};

impl SettingsDialog {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TargetMediaTypeChanged(_)
            | Message::SubDirDepthLimitChanged(_)
            | Message::SimilarityThresholdChanged(_)
            | Message::LocaleChanged(_)
            | Message::ThemeChanged(_)
            | Message::TextScaleChanged(_)
            | Message::FfmpegRecheckRequested
            | Message::FfmpegSelectRequested
            | Message::FfmpegClearRequested
            | Message::CacheDeleteRequested => Task::none(),
            Message::RefreshFileSystemInfo => {
                self.file_system_settings.refresh();
                Task::none()
            }
            Message::RefreshAiCapabilities => self
                .ai_settings
                .update(super::tab::ai_settings::message::Message::RefreshCapabilities)
                .map(Message::AiSettingsTabMessage),
            Message::TabSelect(tab) => {
                let check_ffmpeg = matches!(tab, super::Tab::Ai);
                // T089 (RFC 048 §4): the File system tab's own disk-space
                // figure and delete-button enablement, one of three
                // refresh points ("when the tab opens") - the others are
                // a cache delete completing, and arriving at the Settings
                // page itself (review 191), which this tab-select does
                // not fire again on its own.
                if matches!(tab, super::Tab::FileSystem) {
                    self.file_system_settings.refresh();
                }
                self.tab = tab;
                if check_ffmpeg {
                    let refresh = self
                        .ai_settings
                        .update(super::tab::ai_settings::message::Message::RefreshCapabilities)
                        .map(Message::AiSettingsTabMessage);
                    let ffmpeg = if self.ai_settings.should_check_ffmpeg() {
                        self.ai_settings
                            .update(super::tab::ai_settings::message::Message::CheckFfmpeg)
                            .map(Message::AiSettingsTabMessage)
                    } else {
                        Task::none()
                    };
                    Task::batch([refresh, ffmpeg])
                } else {
                    Task::none()
                }
            }
            Message::GeneralSettingsTabMessage(message) => {
                let task = self
                    .general_settings
                    .update(message.clone())
                    .map(Message::GeneralSettingsTabMessage);

                match message {
                    general_settings::message::Message::TargetMediaTypeChanged(x) => {
                        Task::batch([task, Task::done(Message::TargetMediaTypeChanged(x))])
                    }
                    general_settings::message::Message::SubDirDepthLimitChanged(x) => {
                        Task::batch([task, Task::done(Message::SubDirDepthLimitChanged(x))])
                    }
                    general_settings::message::Message::SimilarityThresholdChanged(v) => {
                        Task::batch([task, Task::done(Message::SimilarityThresholdChanged(v))])
                    }
                    general_settings::message::Message::LocaleChanged(l) => {
                        Task::batch([task, Task::done(Message::LocaleChanged(l))])
                    }
                    general_settings::message::Message::ThemeChanged(t) => {
                        Task::batch([task, Task::done(Message::ThemeChanged(t))])
                    }
                    general_settings::message::Message::TextScaleChanged(s) => {
                        Task::batch([task, Task::done(Message::TextScaleChanged(s))])
                    }
                }
            }
            Message::AiSettingsTabMessage(message) => {
                let event = match message {
                    super::tab::ai_settings::message::Message::FfmpegRecheckRequested => {
                        Some(Message::FfmpegRecheckRequested)
                    }
                    super::tab::ai_settings::message::Message::SelectFfmpegDirectory => {
                        Some(Message::FfmpegSelectRequested)
                    }
                    super::tab::ai_settings::message::Message::ClearFfmpegSelection => {
                        Some(Message::FfmpegClearRequested)
                    }
                    _ => None,
                };
                let task = self
                    .ai_settings
                    .update(message)
                    .map(Message::AiSettingsTabMessage);
                if let Some(event) = event {
                    Task::batch([task, Task::done(event)])
                } else {
                    task
                }
            }
            Message::FileSystemSettingsTabMessage(message) => {
                let event = matches!(
                    message,
                    super::tab::file_system_settings::message::Message::CacheDeleteRequested
                )
                .then_some(Message::CacheDeleteRequested);
                let task = self
                    .file_system_settings
                    .update(message)
                    .map(Message::FileSystemSettingsTabMessage);
                if let Some(event) = event {
                    Task::batch([task, Task::done(event)])
                } else {
                    task
                }
            }
            Message::AboutTabMessage(message) => {
                self.about.update(message).map(Message::AboutTabMessage)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use arama_env::{
        TextScale, ThemePreset, ffmpeg_location::FfmpegLocationPreference,
        target_media_type::TargetMediaType,
    };
    use arama_i18n::Locale;

    use super::{Message, SettingsDialog};
    use crate::dialog::settings_dialog::{Tab, tab::file_system_settings::FS_INFO_COMPUTE_COUNT};

    fn dialog() -> SettingsDialog {
        SettingsDialog::new(
            &TargetMediaType::default(),
            0,
            0.5,
            Locale::default(),
            ThemePreset::default(),
            TextScale::default(),
            FfmpegLocationPreference::default(),
        )
    }

    /// T089 (RFC 048 §4) §6.2: "when the tab opens" is one of the two
    /// named refresh points for the File system tab's disk-space figure.
    #[test]
    fn selecting_the_file_system_tab_refreshes_its_info() {
        let mut dialog = dialog();
        FS_INFO_COMPUTE_COUNT.with(|c| c.set(0));

        let _ = dialog.update(Message::TabSelect(Tab::FileSystem));

        assert_eq!(
            FS_INFO_COMPUTE_COUNT.with(|c| c.get()),
            1,
            "opening the File system tab must refresh its info exactly once"
        );
    }

    /// Selecting a different tab must not touch it.
    #[test]
    fn selecting_a_different_tab_does_not_refresh_file_system_info() {
        let mut dialog = dialog();
        FS_INFO_COMPUTE_COUNT.with(|c| c.set(0));

        let _ = dialog.update(Message::TabSelect(Tab::General));

        assert_eq!(FS_INFO_COMPUTE_COUNT.with(|c| c.get()), 0);
    }

    /// The other named refresh point: the app sends this once a cache
    /// delete actually completes.
    #[test]
    fn refresh_file_system_info_message_refreshes_it() {
        let mut dialog = dialog();
        FS_INFO_COMPUTE_COUNT.with(|c| c.set(0));

        let _ = dialog.update(Message::RefreshFileSystemInfo);

        assert_eq!(FS_INFO_COMPUTE_COUNT.with(|c| c.get()), 1);
    }
}
