use arama_env::MAX_THUMBNAIL_SIZE;
use arama_i18n::t;
use iced::{
    Alignment::Center,
    Element,
    Length::Fill,
    widget::{
        Row, mouse_area, row,
        scrollable::{Direction, Scrollbar},
        space, text,
    },
    widget::{column, container, scrollable},
};
use lucide_icons::iced::{icon_arrow_left, icon_arrow_right, icon_external_link, icon_folder_open};

use crate::media_preview;

use super::{MediaFocusDialog, message::Message};
use crate::dialog::similarity_read_outcome::{absence_message, status_line};
use crate::similarity_badge;

impl MediaFocusDialog {
    pub fn view(&self) -> Element<'_, Message> {
        let tokens = arama_theme::tokens();
        let path = self.history[self.history_index].clone();

        let path_text = container(text(path.to_string_lossy().to_string())).center_x(Fill);

        // T110 (handoff §6.1, §6.5): arama decodes this file itself,
        // off the UI thread (`self.preview_store`) - no `Handle::
        // from_path` here any more, so a missing, damaged or video
        // file says why instead of crashing the software renderer
        // (upstream iced #3554 item 2) or drawing nothing.
        let preview = self.preview_store.preview(&path);
        let img = media_preview::view::full(&preview);
        let img_container = if self.actual_size {
            scrollable(
                container(img)
                    .width(Fill)
                    .height(Fill)
                    .center(Fill)
                    .padding(10),
            )
            .direction(Direction::Both {
                vertical: Scrollbar::default(),
                horizontal: Scrollbar::default(),
            })
            .width(Fill)
            .height(Fill)
        } else {
            scrollable(container(img).width(Fill).center(Fill))
                .width(Fill)
                .height(Fill)
        };
        let content = mouse_area(img_container)
            .on_double_click(Message::ViewSizeToggle)
            .interaction(iced::mouse::Interaction::Pointer);

        let main_media = column![path_text, content].spacing(10);

        let cache_lookup_strategy_select = row![
            text(t("focus.strategy")),
            snora::design::select(
                &tokens,
                &super::CacheLookupStrategy::ALL[..],
                Some(&self.cache_lookup_strategy),
                Message::CacheLookupStrategyChanged,
                arama_theme::direction(),
            )
            .opened(self.cache_lookup_select_open)
            .on_open_change(Message::CacheLookupSelectOpenChanged)
        ]
        .spacing(10)
        .padding([0, 20])
        .align_y(Center);

        // T105 rework (review 206 R3): whether pressing ←/→ *right now*
        // leaves that same button enabled afterward - the only case
        // `.keeps_focus` is correct for (handoff §10's prohibited
        // shortcut: a control that disables itself registers no focus
        // target at all, so the declaration would do nothing). ←
        // stays enabled after a press only when the new index would
        // still be `> 0` (i.e. the current index is `> 1`); → stays
        // enabled only when the new index would still be `< len - 1`
        // (i.e. the current index is `< len - 2`). The other end for
        // each disables the pressed button itself - a replacement,
        // fixed in `update.rs` instead by explicitly focusing the
        // other arrow.
        let history_previous_stays_enabled_after_press = 1 < self.history_index;
        let history_next_stays_enabled_after_press = self.history_index + 2 < self.history.len();

        let mut history_previous_button =
            snora::design::control(&tokens, icon_arrow_left(), arama_theme::direction())
                // T102 §6.11: a mark alone - an icon, no words.
                .mark_alone()
                .style(arama_theme::primary)
                .id(Self::HISTORY_PREVIOUS_ID)
                .on_press_maybe(if 0 < self.history_index {
                    Some(Message::HistoryPrevious)
                } else {
                    None
                });
        if history_previous_stays_enabled_after_press {
            history_previous_button =
                history_previous_button.keeps_focus(Self::HISTORY_PREVIOUS_ID);
        }

        let mut history_next_button =
            snora::design::control(&tokens, icon_arrow_right(), arama_theme::direction())
                // T102 §6.11: a mark alone - an icon, no words.
                .mark_alone()
                .style(arama_theme::primary)
                .id(Self::HISTORY_NEXT_ID)
                .on_press_maybe(if self.history_index < self.history.len() - 1 {
                    Some(Message::HistoryNext)
                } else {
                    None
                });
        if history_next_stays_enabled_after_press {
            history_next_button = history_next_button.keeps_focus(Self::HISTORY_NEXT_ID);
        }

        let open_with_default_button =
            snora::design::control(&tokens, icon_external_link(), arama_theme::direction())
                // T102 §6.11: a mark alone - an icon, no words.
                .mark_alone()
                .style(arama_theme::primary)
                .on_press(Message::OpenWithDefault);

        let explore_button =
            snora::design::control(&tokens, icon_folder_open(), arama_theme::direction())
                // T102 §6.11: a mark alone - an icon, no words.
                .mark_alone()
                .style(arama_theme::primary)
                .on_press(Message::FileManagerShow);

        let control_buttons = row![
            cache_lookup_strategy_select,
            history_previous_button,
            history_next_button,
            open_with_default_button,
            explore_button
        ]
        .spacing(10);

        let view_control = container(control_buttons).center_x(Fill);

        let similar_media_items_footer = if let Some(x) = &self.hovered_media_item_path_str {
            container(text(x))
        } else {
            container(space())
        }
        .height(20);

        let status: Element<'_, Message> =
            status_line(self.has_read_error, self.ffmpeg_missing_with_videos);

        // RFC 036: an empty `similar_media` must still render text
        // explaining why, unless a read failure already explained it via
        // `status` above - showing both would contradict "results may be
        // incomplete" with a confident "nothing similar found".
        let body: Element<'_, Message> = if self.similar_media.is_empty() {
            if self.has_read_error {
                container(space()).into()
            } else {
                absence_message(self.nothing_indexed)
            }
        } else {
            // T087 (RFC 054 §3.5, handoff §6.4): only the *current*
            // strip item is wrapped in one `snora::design::control`
            // (`CURRENT_STRIP_ITEM_ID`) - the strip's single roving Tab
            // stop. `on_release` (not `on_press`) makes a click set an
            // item current without changing what a double click already
            // does (compatibility §12) - same reasoning as the gallery's
            // `ImageCell`.
            let similar_media_items =
                self.similar_media
                    .iter()
                    .enumerate()
                    .fold(row![], |r: Row<_>, (index, x)| {
                        // T110 (handoff §6.1, §6.5, R9): arama decodes
                        // this strip item itself, off the UI thread
                        // (`self.strip_preview_store`) - no
                        // `Handle::from_path` here any more.
                        let decode_path = MediaFocusDialog::strip_decode_path(x);
                        let preview = self.strip_preview_store.preview(&decode_path);
                        let image_or_words =
                            media_preview::view::compact(&preview, MAX_THUMBNAIL_SIZE as u32);
                        let item = mouse_area(image_or_words)
                            .on_enter(Message::MediaItemEnter(x.path.clone()))
                            .on_release(Message::SelectCurrentItem(index))
                            .on_double_click(Message::SimilarMediaItemDoubleClicked(
                                x.path.to_owned().into(),
                            ))
                            .interaction(iced::mouse::Interaction::Pointer);
                        // T110 (review 209 round 4, R18): each strip cell
                        // reports itself in and out of view with its own
                        // two `iced::widget::Sensor`s, keyed by
                        // `decode_path` - see `arama_ui_widgets::
                        // media_preview::visibility`'s own doc comment.
                        let tracked = media_preview::tracked(
                            item,
                            decode_path.clone(),
                            Message::StripCellNear,
                            Message::StripCellFar(decode_path.clone()),
                            Message::StripCellInView,
                            Message::StripCellOutOfView(decode_path.clone()),
                            Message::StripCellResized,
                        );

                        let cell: Element<'_, Message> = if self.current_strip_index == Some(index)
                        {
                            snora::design::control(&tokens, tracked, arama_theme::direction())
                                .id(Self::CURRENT_STRIP_ITEM_ID)
                                .on_press(Message::Activate)
                                // T102 §6.11: a wrapper that must keep
                                // its content's size - only the
                                // current strip item, never disabled,
                                // same reasoning as the gallery's
                                // current cell.
                                .mark_alone()
                                .padding(0)
                                .into()
                        } else {
                            tracked
                        };
                        r.push(
                            column![cell, similarity_badge(x.similarity)]
                                .spacing(5)
                                .padding(10),
                        )
                    });
            // T110 (review 209 round 4, R18): no `on_scroll` here any
            // more - each strip cell reports itself in and out of view
            // with its own sensor, above.
            mouse_area(
                scrollable(container(similar_media_items))
                    .id(Self::STRIP_SCROLLABLE_ID)
                    .horizontal(),
            )
            .on_exit(Message::MediaItemExit)
            .into()
        };
        let similar_media = column![status, body, similar_media_items_footer];

        let close_button =
            snora::design::control(&tokens, text(t("focus.close")), arama_theme::direction())
                .style(arama_theme::primary)
                .id(Self::CLOSE_BUTTON_ID)
                .on_press(Message::CloseClick);
        let footer = container(close_button).center_x(Fill).padding(10);

        column![main_media, view_control, similar_media, footer]
            .spacing(20)
            .into()
    }
}

#[cfg(test)]
mod tests;
