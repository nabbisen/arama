//! T110 (handoff §6.3, §6.6): the two view functions every one of the
//! four sites draws a [`Preview`] with. Each site wraps the element
//! this returns in whatever `mouse_area`/`snora::design::control` it
//! already used for its old `image(..)` - focus, Tab stops and ids are
//! unchanged (handoff §5) because none of that wrapping moves.

use iced::Length::Fill;
use iced::widget::{column, container, image, space, text};
use iced::{Alignment::Center, Element};
use lucide_icons::iced::icon_image_off;

use arama_i18n::t;

use super::decode::Unavailable;
use super::store::Preview;

/// A cell-sized preview: the gallery, the media viewer's strip, and
/// the *Similarity pairs* list (handoff §6.3). `size_px` is the cell's
/// side - unchanged whether `preview` is loading, shown or
/// unavailable (handoff §5: "no page-layout change").
pub fn compact<'a, Message: 'a>(preview: &Preview, size_px: u32) -> Element<'a, Message> {
    match preview {
        Preview::Shown(handle) => image(handle.clone())
            .width(size_px)
            .height(size_px)
            .content_fit(iced::ContentFit::Cover)
            .into(),
        // No text: a fast load must not flash (handoff §6.3).
        Preview::Loading => container(space()).width(size_px).height(size_px).into(),
        Preview::Unavailable(_) => container(
            column![
                icon_image_off(),
                text(t("preview.compact.unavailable")).align_x(Center),
            ]
            .align_x(Center)
            .spacing(4)
            .width(Fill),
        )
        // `.center(Fill)` sets width *and* height to `Fill` to center
        // its content - called before the fixed cell size below, so
        // the fixed size (not `Fill`) is what actually lands; this
        // container must never be wider than the cell (handoff §6.3),
        // and a fast-failing `Unavailable` must not grow or shrink the
        // cell relative to `Shown`/`Loading` either.
        .center(Fill)
        .width(size_px)
        .height(size_px)
        .padding(4)
        .into(),
    }
}

/// The media viewer's main image. Returns only the content - the
/// caller keeps its own actual-size scrollable/container wrapping
/// exactly as it is today (`container(..).center(Fill)` already
/// centres whichever of these three this returns, handoff §6.3: "the
/// full sentence... centred in the image area").
pub fn full<'a, Message: 'a>(preview: &Preview) -> Element<'a, Message> {
    match preview {
        Preview::Shown(handle) => image(handle.clone()).into(),
        // Review 209, R8: centred, not left-aligned, and given the
        // width to actually wrap into more than one line - a bare
        // `text(..)` shrinks to its own natural (unwrapped) width, at
        // which "centred" and "left-aligned" would look identical; the
        // caller's own `container(..).width(Fill).center(Fill)`
        // (`media_focus_dialog/view.rs`) is what gives this `Fill` an
        // actual extent to wrap and centre within.
        Preview::Loading => text(t("preview.full.loading"))
            .width(Fill)
            .align_x(Center)
            .into(),
        Preview::Unavailable(reason) => text(full_sentence(*reason))
            .width(Fill)
            .align_x(Center)
            .into(),
    }
}

fn full_sentence(reason: Unavailable) -> String {
    let key = match reason {
        Unavailable::Missing => "preview.full.missing",
        Unavailable::Unreadable => "preview.full.unreadable",
        Unavailable::NotAnImage => "preview.full.not_an_image",
        Unavailable::TooLarge => "preview.full.too_large",
        Unavailable::Video => "preview.full.video",
    };
    t(key)
}

#[cfg(test)]
mod tests;
