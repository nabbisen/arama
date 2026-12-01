use arama_env::MAX_THUMBNAIL_SIZE;
use arama_env::MIN_THUMBNAIL_SIZE;
use arama_i18n::t;
use iced::Element;
use iced::widget::row;
use iced::widget::text;
use snora::LayoutDirection;

use super::SLIDER_STEP;

use super::ThumbnailSizeSlider;
use super::message::Message;

impl ThumbnailSizeSlider {
    pub fn view(&self) -> Element<'_, Message> {
        row![
            text(t("footer.thumbnail_size")),
            // Fixed rather than the default `Fill`: this row now sits under
            // a `Shrink`-sized ancestor (T055, footer/view.rs) so its size
            // comes from its content, not the other way round. A `Fill`
            // child has no content size to contribute, so the slider would
            // resolve to ~0 width instead of actually reserving room for
            // itself.
            // T086: snora's `slider` is `f32`-only, unlike iced's own
            // generic one - this crosses to/from `u16` at the boundary,
            // the value itself (a thumbnail size in px) unchanged.
            snora::design::slider(
                &arama_theme::tokens(),
                MIN_THUMBNAIL_SIZE as f32..=MAX_THUMBNAIL_SIZE as f32,
                self.value as f32,
                |v| Message::ValueChanged(v.round() as u16),
                LayoutDirection::Ltr,
            )
            .step(SLIDER_STEP as f32)
            .width(120.0)
        ]
        .spacing(10)
        .into()
    }
}
