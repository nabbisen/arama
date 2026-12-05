use iced::{
    Element,
    Length::Fill,
    widget::{column, container, row, scrollable, text},
};

use super::{CacheActivityBlocker, SettingsDialog, Tab, message::Message};

impl SettingsDialog {
    /// `cache_delete_blocker` is supplied by the caller (`App`) every
    /// frame, derived from its own `CacheActivity` - `None` means
    /// `Idle` (T100, handoff §11). Only the File system tab needs it.
    ///
    /// Review 201 R2: `pending_indexing_wait_reason`, also supplied by
    /// the caller every frame (the single source: `App`'s own
    /// `pending_indexing_wait_reason()`) - shown under the General
    /// tab's own Media/Sub-folders controls for as long as a change
    /// there is deferred waiting for a delete/prune to finish. Only
    /// the General tab needs it.
    pub fn view(
        &self,
        cache_delete_blocker: Option<CacheActivityBlocker>,
        pending_indexing_wait_reason: Option<&str>,
    ) -> Element<'_, Message> {
        let tokens = arama_theme::tokens();
        let tab_menus = Tab::all().iter().fold(row![].spacing(5), |acc, x| {
            let mut menu = snora::design::control(&tokens, text(x.label()))
                .style(arama_theme::primary)
                .on_press(Message::TabSelect(x.to_owned()));
            // T100 (RFC 054 §3.3, handoff §6.6): a stable id only on the
            // one tab button anything outside this dialog refocuses to.
            if let Some(id) = x.button_id() {
                menu = menu.id(id);
            }
            acc.push(menu)
        });

        let tab = match self.tab {
            Tab::General => self
                .general_settings
                .view(pending_indexing_wait_reason)
                .map(Message::GeneralSettingsTabMessage),
            Tab::Ai => self.ai_settings.view().map(Message::AiSettingsTabMessage),
            Tab::FileSystem => self
                .file_system_settings
                .view(cache_delete_blocker)
                .map(Message::FileSystemSettingsTabMessage),
            Tab::About => self.about.view().map(Message::AboutTabMessage),
        };

        // T063 (RFC 052 §2): a fixed-size, non-scrolling box here let a
        // `Fill`-constrained column (`general_settings::view`, no
        // `scrollable` of its own) starve later rows to zero height
        // once content grew past 400px - first seen with the Larger
        // text step at the 760x520 minimum window. Scrolling the tab's
        // own content, not just its container, keeps the box's size
        // stable while letting content that outgrows it scroll instead
        // of being silently dropped.
        column![
            tab_menus,
            container(scrollable(tab).height(Fill))
                .width(600)
                .height(400)
        ]
        .spacing(10)
        .into()
    }
}
