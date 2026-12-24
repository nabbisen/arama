use arama_i18n::t;
use iced::{
    Alignment::{self, Center},
    Element,
    Length::Fill,
    widget::{column, container, row, scrollable, text},
};

use super::{Setup, message::Message};

impl Setup {
    pub fn view(&self) -> Element<'_, Message> {
        let tokens = arama_theme::tokens();
        let downloader = self.downloader.view().map(Message::DownloaderMessage);

        let download_button =
            snora::design::control(&tokens, text(t("setup.download")), arama_theme::direction())
                .padding(arama_theme::scaled(10.0))
                .style(arama_theme::primary)
                .on_press_maybe(
                    if self.disk_status.can_download
                        && self.downloader.can_start_downloads()
                        && !self.downloader.is_downloading
                    {
                        Some(Message::Download)
                    } else {
                        None
                    },
                );

        let buttons = container(
            row![
                download_button,
                snora::design::control(&tokens, text(t("setup.skip")), arama_theme::direction())
                    .style(arama_theme::secondary)
                    .on_press_maybe(if !self.downloader.is_downloading {
                        Some(Message::Skip)
                    } else {
                        None
                    })
            ]
            .align_y(Alignment::Center)
            .spacing(40)
            .padding([10, 0]),
        );

        let mut content = column![downloader].align_x(Center).spacing(20);
        if let Some(message) = &self.disk_status.message {
            content = content.push(text(message.clone()));
        }
        content = content.push(buttons);

        // T063: `.center(Fill)` alone let the download button end up
        // below the window's own bottom edge once Larger text (RFC 052
        // §2) made the centered content taller than the 760x520
        // minimum window - centering a column taller than its viewport
        // pushes its lower half out of view with nothing to scroll
        // with. Scrolling keeps every control reachable; the centered
        // look survives for content that already fits, since a
        // scrollable's viewport is at least as tall as its content in
        // that case.
        scrollable(container(content).width(Fill).center_x(Fill))
            .height(Fill)
            .into()
    }
}
