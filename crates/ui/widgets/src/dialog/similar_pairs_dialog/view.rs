use arama_env::MAX_THUMBNAIL_SIZE;
use arama_i18n::{t, t_with};
use iced::widget::{column, container, mouse_area, row, space, text};
use iced::{Element, Length::Fill, widget::scrollable};

use crate::dialog::similarity_read_outcome::{absence_message, status_line};
use crate::media_preview;
use crate::similarity_badge;

use super::{SimilarPairsDialog, message::Message};

/// T104 R1 rework (review 205): the gap between a pair's two thumbnails,
/// reused both for the thumbnails' own `row` spacing and for computing
/// `SCORE_BADGE_WIDTH` below - one number, not two that could drift.
const PAIR_THUMBNAILS_SPACING: u16 = 10;

/// T104 R1 rework (review 205): `similarity_badge` draws its fill bar as
/// wide as the room it is given (`.width(Fill)` on its own inner `row`).
/// Before this fix, the *current* row's badge was wrapped (with its two
/// thumbnails) in `snora::design::control`, which clamps width to its
/// content's own size - so its badge ended up exactly this wide. Every
/// *other* row's badge, pushed bare into the list's `Shrink` column,
/// instead filled the whole dialog's width, because a `Fill` child still
/// claims all the room a `Shrink` parent is handed from above. The
/// result: a lower score's bar visually read as far larger than a
/// higher score's (measured in review 205: 708px at 99.9% vs. 1171px at
/// 99.8%). Fixing it means giving *every* row's badge this same fixed
/// width - derived from `MAX_THUMBNAIL_SIZE` and the spacing above, not
/// a new number - so `Fill` has nowhere to go but this one value,
/// whichever row it is.
const SCORE_BADGE_WIDTH: u32 = (MAX_THUMBNAIL_SIZE as u32) * 2 + PAIR_THUMBNAILS_SPACING as u32;

impl SimilarPairsDialog {
    pub fn view(&self) -> Element<'_, Message> {
        // T104 (handoff §6.2): built once, used by both the searching
        // state's early return below and the normal-result column at
        // the end of this function - the same id (`CLOSE_BUTTON_ID`) in
        // both, so Tab reaches it and focus-return to the header's
        // button works from either state (RFC 054 §3.3/§5).
        let close_button = snora::design::control(
            &arama_theme::tokens(),
            text(t("focus.close")),
            arama_theme::direction(),
        )
        .style(arama_theme::primary)
        .id(Self::CLOSE_BUTTON_ID)
        .on_press(Message::CloseClick);
        let footer = container(close_button).center_x(Fill).padding(10);

        // RFC 047 S6 / review 161 #3: the scan runs in the background
        // and produces one result when it completes - it does not
        // stream partial *results* (that remains a non-goal, RFC 047
        // S5). But §6 asks for more than "it is running": a determinate
        // count of how far it has got, which `scanning_text` below
        // renders from `self.scan_progress` once scoring has a real
        // denominator.
        let pairs = match &self.pairs {
            Some(x) => x,
            None => {
                let (compared, total) = self.scan_progress;
                let status =
                    container(text(scanning_text(compared, total)).size(arama_theme::body_size()));
                // T104 (handoff §6.2, §9): Close must be on screen while
                // the search runs too, not only once a result arrives -
                // T103's capture found the searching state had no Close
                // at all.
                return column![status, footer].spacing(10).padding([10, 0]).into();
            }
        };

        let status: Element<'_, Message> =
            status_line(self.has_read_error, self.ffmpeg_missing_with_videos);

        let truncation_notice: Element<'_, Message> =
            match truncation_notice_text(pairs.len(), self.total_found) {
                Some(notice) => text(notice).size(arama_theme::body_size()).into(),
                None => container(space()).into(),
            };

        let header = if let Some(x) = &self.hovered_media_item_path_str {
            container(text(x))
        } else {
            container(space())
        }
        .height(20);

        // RFC 036: an empty `pairs` must still render text explaining why,
        // unless a read failure already explained it via `status` above -
        // showing both would contradict "results may be incomplete" with
        // a confident "nothing similar found".
        let body: Element<'_, Message> = if pairs.is_empty() {
            if self.has_read_error {
                container(space()).into()
            } else {
                absence_message(self.nothing_indexed)
            }
        } else {
            // T087 (RFC 054 §3.5, handoff §6.4): only the *current*
            // pair's row is wrapped in one `snora::design::control`
            // (`CURRENT_PAIR_ID`) - the list's single roving Tab stop,
            // never one control per pair (handoff §10). `on_release` on
            // each image (not `on_press`) makes a click set the pair
            // current without changing what a double click already does
            // (compatibility §12) - the same reasoning as the gallery's
            // `ImageCell` (see that module's doc comment).
            let pairs_columns =
                pairs
                    .iter()
                    .enumerate()
                    .fold(column![].spacing(10), |c, (index, x)| {
                        // T104 R1 rework (review 205): fixed width, the
                        // same for every row - see `SCORE_BADGE_WIDTH`'s
                        // own doc comment above for why `similarity_badge`
                        // cannot be pushed in bare.
                        let score_badge = container(similarity_badge(x.similarity))
                            .width(SCORE_BADGE_WIDTH)
                            .id(SimilarPairsDialog::SCORE_BADGE_ID);
                        // T110 (handoff §6.1, §6.5, R9): arama decodes
                        // both of this pair's images itself, off the UI
                        // thread (`self.preview_store`) - no
                        // `Handle::from_path` here any more.
                        let [left_decode_path, right_decode_path] =
                            SimilarPairsDialog::pair_decode_paths(x);
                        let left_preview = self.preview_store.preview(&left_decode_path);
                        let right_preview = self.preview_store.preview(&right_decode_path);
                        let left_item = mouse_area(media_preview::view::compact(
                            &left_preview,
                            MAX_THUMBNAIL_SIZE as u32,
                        ))
                        .on_enter(Message::MediaItemEnter(x.left.path.to_owned()))
                        .on_release(Message::SelectCurrentPair(index))
                        .on_double_click(Message::MediaItemDoubleClicked(x.left.path.to_owned()))
                        .interaction(iced::mouse::Interaction::Pointer);
                        let right_item = mouse_area(media_preview::view::compact(
                            &right_preview,
                            MAX_THUMBNAIL_SIZE as u32,
                        ))
                        .on_enter(Message::MediaItemEnter(x.right.path.to_owned()))
                        .on_release(Message::SelectCurrentPair(index))
                        .on_double_click(Message::MediaItemDoubleClicked(x.right.path.to_owned()))
                        .interaction(iced::mouse::Interaction::Pointer);
                        // T110 (review 209 round 4, R18): each of a
                        // pair's two images reports itself in and out
                        // of view with its own two `iced::widget::
                        // Sensor`s, keyed by its own decode path - see
                        // `arama_ui_widgets::media_preview::visibility`'s
                        // own doc comment.
                        let left_tracked = media_preview::tracked(
                            left_item,
                            left_decode_path.clone(),
                            Message::CellNear,
                            Message::CellFar(left_decode_path.clone()),
                            Message::CellInView,
                            Message::CellOutOfView(left_decode_path.clone()),
                            Message::CellResized,
                        );
                        let right_tracked = media_preview::tracked(
                            right_item,
                            right_decode_path.clone(),
                            Message::CellNear,
                            Message::CellFar(right_decode_path.clone()),
                            Message::CellInView,
                            Message::CellOutOfView(right_decode_path.clone()),
                            Message::CellResized,
                        );
                        let row_content = column![
                            score_badge,
                            row![left_tracked, right_tracked]
                                .spacing(PAIR_THUMBNAILS_SPACING as u32),
                        ];

                        let row_element: Element<'_, Message> =
                            if self.current_pair_index == Some(index) {
                                snora::design::control(
                                    &arama_theme::tokens(),
                                    row_content,
                                    arama_theme::direction(),
                                )
                                .id(Self::CURRENT_PAIR_ID)
                                .on_press(Message::Activate)
                                // T102 §6.11: a wrapper that must keep
                                // its content's size - only the
                                // current pair's row, never disabled,
                                // same reasoning as the gallery's
                                // current cell.
                                .mark_alone()
                                .padding(0)
                                .into()
                            } else {
                                row_content.into()
                            };
                        c.push(row_element)
                    });
            // T104 (handoff §6.1, §14): `.height(Fill)` on the
            // scrollable itself - `mouse_area::size()` forwards straight
            // to its content's size (`iced_widget-0.14.2/src/mouse_
            // area.rs:187-189`), so the `Fill` is not lost one level up.
            // Without it the scrollable (default `Length::Shrink` on
            // both axes) grows to its content's full height, with
            // nothing to stop it: the surrounding `column` is itself
            // `Shrink`, so a long list pushed `footer` (Close) past the
            // dialog's, and the window's, bottom edge - T103's finding.
            // Never a fixed number here or on the dialog (handoff §10):
            // `Fill` takes exactly the room left after `status`,
            // `truncation_notice`, `header` and `footer` claim their own
            // `Shrink` height, whatever that room is at the current
            // window size.
            // T110 (review 209 round 4, R18): no `on_scroll` here any
            // more - each image reports itself in and out of view with
            // its own sensor, above.
            mouse_area(
                scrollable(pairs_columns)
                    .id(Self::SCROLLABLE_ID)
                    .height(Fill),
            )
            .on_exit(Message::MediaExit)
            .into()
        };

        column![status, truncation_notice, header, body, footer]
            .spacing(10)
            .padding([10, 0])
            .into()
    }
}

/// RFC 047 S3.3: `Some` only when the cap actually truncated something -
/// a cap that kept everything says nothing ("showing 50 of 50" would be
/// noise, not information). Distinguishes "these are the similar pairs"
/// from "these are the top N of M" (RFC 036's absence states made the
/// same distinction one level up, for zero results versus none
/// indexed). Pure and separate from `view()` so the condition and the
/// substitution are directly testable without rendering anything,
/// mirroring `similarity_read_outcome::status_line_text`.
fn truncation_notice_text(retained: usize, total_found: usize) -> Option<String> {
    (total_found > retained).then(|| {
        t_with(
            "similarity.pairs_truncated",
            &[
                ("{retained}", &retained.to_string()),
                ("{total}", &total_found.to_string()),
            ],
        )
    })
}

/// RFC 047 S6 / review 161 #3: `total == 0` means scoring has not
/// started yet (still reading the cache, or nothing to compare) - the
/// generic "it is running" sentence is all that is honest to show, since
/// there is no real denominator yet. Once `total > 0`, a determinate "N
/// of M" replaces it. Pure and separate from `view()` for the same
/// reason as `truncation_notice_text` above.
fn scanning_text(compared: usize, total: usize) -> String {
    if total == 0 {
        t("similarity.scanning")
    } else {
        t_with(
            "similarity.scan_progress",
            &[
                ("{compared}", &compared.to_string()),
                ("{total}", &total.to_string()),
            ],
        )
    }
}

#[cfg(test)]
mod tests;
