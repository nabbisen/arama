use arama_i18n::t;
use iced::{
    Element,
    widget::{column, container, space, text},
};

use super::{ContextMenu, ContextMenuState, message::Message, placement::Placed};

impl ContextMenu {
    /// T087 rework (review 202 round 2, R9): placed by `Placed`, which
    /// measures the real window and the real menu content at layout
    /// time and opens up/left instead of down/right on whichever axis
    /// does not otherwise fit - see that module's own doc comment. The
    /// `None` state keeps the plain, un-placed `container(space())` it
    /// always had: there is nothing to place.
    pub fn view(&self) -> Element<'_, Message> {
        match &self.state {
            ContextMenuState::ImageCell(path) => {
                let tokens = arama_theme::tokens();
                let content = column![
                    snora::design::control(
                        &tokens,
                        text(t("context_menu.open_with_default")),
                        arama_theme::direction(),
                    )
                    .style(arama_theme::primary)
                    .on_press(Message::OpenWithDefault(path.to_path_buf())),
                    snora::design::control(
                        &tokens,
                        text(t("context_menu.file_manager")),
                        arama_theme::direction(),
                    )
                    .style(arama_theme::primary)
                    .on_press(Message::FileManagerShow(path.to_path_buf())),
                ]
                .width(self.thumbnail_size as f32)
                .spacing(5);
                Placed::new(content, self.point).into()
            }
            ContextMenuState::None => container(space()).into(),
        }
    }
}
