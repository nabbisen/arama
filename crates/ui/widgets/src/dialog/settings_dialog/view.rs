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
        let tab_menus = Tab::all()
            .iter()
            .fold(row![].spacing(5), |acc, x| {
                let mut menu =
                    snora::design::control(&tokens, text(x.label()), arama_theme::direction())
                        .style(arama_theme::primary)
                        .on_press(Message::TabSelect(x.to_owned()));
                // T101 (snora 0.69 §6.8; 0.66 §2's `keeps_focus(id)`): each
                // tab button names itself as the control a press on it must
                // not drop focus from, replacing `.id(id)` (which
                // `keeps_focus` already sets, per `Control::keeps_focus`'s
                // own doc) plus `update.rs`'s former `operation::focus`
                // restore. `update.rs`'s `TabSelect` arm no longer restores
                // focus by hand - see its own comment.
                if let Some(id) = x.button_id() {
                    menu = menu.keeps_focus(id);
                }
                acc.push(menu)
            })
            // T102 round 4 (review 207, R2 final): `.wrap()`, applied
            // after every tab button has been pushed (`Row::wrap` only
            // exists on the fully-built row, not the fold's own
            // accumulator - confirmed by a compile error when this was
            // first tried on the initial `row![]`) - same fix as
            // `header/view.rs` and `cache_page/view.rs`'s own prune
            // row, so a fourth tab that no longer fits on one line
            // (confirmed at `ja`/Light/760x520/Larger, where 0.74's
            // wider target floor plus this task's own text-size change
            // leaves no room left) moves to a second line instead of
            // shrinking to zero width. Labels, padding and the room
            // stay exactly as they are; this only lets the row wrap.
            // T096 replaces this tab bar later (RFC 055 §3.1).
            .wrap();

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
