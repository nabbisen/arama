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
                // T101 (snora 0.69 §6.8): this used to restore focus to
                // the tab button by hand after the press replaced the
                // panel below it (T087, RFC 054 §3.3, handoff §6.7),
                // because snora 0.65 dropped focus whenever a press
                // changed the page's total count of focus targets - the
                // four tabs' panels differ in that count. `view.rs` now
                // declares each tab button `.keeps_focus(id)` (0.66
                // §2), so snora itself keeps focus on the pressed tab
                // button "whatever the page gained or lost" (0.69
                // guide §6); a restore here would be dead code behind
                // nothing (handoff §10). Proven by
                // `focus_continuity_after_activation.rs`'s
                // `focus_stays_on_the_settings_tab_button_after_it_is_selected`
                // (review 203 R3: rewritten to read focus after the next
                // frame with nothing applied by hand, so it actually
                // tests `keeps_focus`, not just that the id is
                // reachable) - not
                // `focus_after_the_rail_navigates_to_settings_then_one_tab`,
                // which is a rail test and proves a different claim
                // (that the rail item itself, not a Settings tab button,
                // keeps focus).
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
mod tests;
