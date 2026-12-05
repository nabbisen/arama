use arama_i18n::t;
use iced::{
    Element,
    Length::{Fill, Shrink},
    widget::{column, container, row, space, text, text::Wrapping},
};

use super::{Footer, message::Message};

fn files_line(files_count: usize) -> String {
    format!("{} {}", files_count, t("footer.files_count"))
}

fn dirs_line(dirs_count: usize) -> String {
    format!("({} {})", dirs_count, t("footer.dirs_scanned"))
}

impl Footer {
    /// Review 201 R2: `pending_indexing_wait_reason` is the one
    /// "waiting for the cache to finish being deleted/pruned" line,
    /// already localized by the caller (`App`, via
    /// `PendingIndexingReason::text()` - the single source this
    /// reuses rather than re-deriving) - `None` whenever nothing is
    /// deferred. The Explorer has no status line of its own to attach
    /// this to (confirmed by search), so it shows here instead, the
    /// same place a user watching this screen already looks.
    pub fn view(&self, pending_indexing_wait_reason: Option<&str>) -> Element<'_, Message> {
        let wait_reason: Element<'_, Message> = match pending_indexing_wait_reason {
            Some(reason) => container(text(reason.to_owned()).style(text::secondary)).into(),
            None => container(space()).into(),
        };

        container(
            column![
                wait_reason,
                row![
                    // T055: `Fill` rather than a `FillPortion` tied to the
                    // status group's own portion. The path is already
                    // elided-by-nature (the user can see it in full elsewhere),
                    // so it is the element that absorbs whatever width the
                    // status group doesn't need, in either direction - wide
                    // when status is short (English), narrow when status is
                    // long (Japanese). `Wrapping::None` + `clip(true)` make
                    // that narrowing a horizontal truncation instead of a wrap
                    // that would grow into a second line and hit the same
                    // fixed-height clip this task exists to fix.
                    if let Some(x) = &self.image_cell_path_display {
                        container(text(x.clone()).wrapping(Wrapping::None))
                    } else {
                        container(space())
                    }
                    .align_left(Fill)
                    .clip(true),
                    // `Shrink`, not a fixed portion: this group's width comes
                    // from what the slider + counts + F6 hint actually need in
                    // the active locale, instead of an arbitrary one third of
                    // the footer that Japanese doesn't fit in (T055 §2). The
                    // slider itself is given an explicit width for this to
                    // resolve (see thumbnail_size_slider/view.rs) - a `Fill`
                    // child under a `Shrink` ancestor has no content size to
                    // contribute and collapses instead.
                    container(
                        row![
                            self.thumbnail_size_slider
                                .view()
                                .map(Message::ThumbnailSizeSliderMessage),
                            // T063: plain `row!`s here let a single `text`
                            // widget (the F6 hint) wrap *vertically*, one
                            // character per line, once Larger Japanese text
                            // at the 760x520 minimum left less width than
                            // the group's own content needed - found with a
                            // real capture, not the headless matrix (which
                            // already documents it cannot see this group's
                            // shape: no `scrollable`, and this status group
                            // is exactly the area `is_legitimately_zero_area`
                            // would wrongly treat an eventually-starved label
                            // from, which is why this is fixed here rather
                            // than relied on to fail loudly there).
                            // `Row::wrap()` moves an item that does not fit
                            // onto a new row instead - "0 files"/"(1 dirs
                            // scanned)" stay one line, and the hint moves to
                            // its own line when space runs out, rather than
                            // every glyph in it stacking into an unreadable
                            // column.
                            row![
                                text(files_line(self.files_count)).style(text::secondary),
                                text(dirs_line(self.dirs_count)).style(text::secondary),
                                // RFC 044 §3.1: F6/Shift+F6 zone cycling has no
                                // other discoverable affordance - documentation
                                // alone is close to no binding at all, per
                                // snora's own review. Permanent rather than
                                // shown only on first movement: the footer is
                                // already one of the three zones this hint
                                // explains how to reach, so hiding it after one
                                // use would remove the explanation from the
                                // exact place someone re-orients from. T055
                                // leaves this element untouched - the fix is the
                                // footer's width allocation, not this hint.
                                text(t("footer.f6_hint")).style(text::secondary),
                            ]
                            .spacing(10)
                            .wrap()
                        ]
                        .spacing(30)
                        .wrap()
                    )
                    .align_right(Shrink),
                ]
                .spacing(10),
            ]
            .spacing(6),
        )
        .padding([10, 20])
        .align_right(Fill)
        .height(Shrink)
        .into()
    }
}

#[cfg(test)]
mod tests;
