use arama_i18n::t;
use iced::{
    Element,
    widget::{column, row, text},
};

use super::{ConfirmDialog, message::Message};

impl ConfirmDialog {
    /// T086 (RFC 054 §3.3, §13): Enter on open must never confirm a
    /// destructive action, so initial focus goes here, not on Confirm.
    pub const CANCEL_BUTTON_ID: &'static str = "confirm-dialog-cancel-button";

    pub fn view(&self) -> Element<'_, Message> {
        let tokens = arama_theme::tokens();
        column![
            text(self.title.clone())
                .size(arama_theme::title_size())
                .line_height(arama_theme::title_line_height()),
            text(self.body.clone())
                .size(arama_theme::body_size())
                .line_height(arama_theme::body_line_height()),
            row![
                snora::design::control(
                    &tokens,
                    text(t("confirm.cancel")),
                    arama_theme::direction()
                )
                .style(arama_theme::primary)
                .id(Self::CANCEL_BUTTON_ID)
                .on_press(Message::Cancel),
                snora::design::control(
                    &tokens,
                    text(self.confirm_label.clone()),
                    arama_theme::direction(),
                )
                .style(arama_theme::danger)
                .on_press(Message::Confirm),
            ]
            .spacing(10),
        ]
        .spacing(15)
        .into()
    }
}
