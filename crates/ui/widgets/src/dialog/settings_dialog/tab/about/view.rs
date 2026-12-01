use arama_i18n::t;
use iced::{
    Element,
    widget::container,
    widget::{row, text},
};

use super::{About, message::Message};

impl About {
    pub fn view(&self) -> Element<'_, Message> {
        container(
            row![
                text(t("settings.about.repository")),
                snora::design::button::link(
                    &arama_theme::tokens(),
                    super::REPOSITORY_URL,
                    Message::RepositoryLinkClicked(super::REPOSITORY_URL.to_owned()),
                )
            ]
            .spacing(10),
        )
        .padding([0, 20])
        .into()
    }
}
