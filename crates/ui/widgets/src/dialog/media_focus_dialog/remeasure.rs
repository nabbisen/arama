//! T110 (review 209 round 3, R12/R13): a real, on-demand measurement of
//! the strip's own scrollable (`MediaFocusDialog::STRIP_SCROLLABLE_ID`),
//! along its horizontal scroll axis - the same `iced::advanced::widget::
//! operate` primitive, and the same reasoning, as `crate::core::views::
//! gallery::remeasure` in the main crate (not reusable directly across
//! crates: the id and the axis differ, and this dialog has no grid-
//! width sensor to read).
//!
//! **Why this exists at all (R12):** `self.strip_last_viewport` only
//! updates when a real `on_scroll` fires, and `on_scroll` never fires
//! for a strip short enough to fit entirely inside its own scrollable
//! (`iced_widget-0.14.0/src/scrollable.rs:1586`'s own `notify_viewport`
//! returns `false` on its very first line whenever the content is no
//! larger than the scrollable's own bounds). A dialog opened on an
//! image with few similar items - the common case - therefore never
//! received a single `StripScrolled`, so nothing but the current strip
//! item was ever requested. This module's `task` sidesteps that
//! entirely: it is not an event, it is a *question*, asked of the real
//! tree whenever anything that might change what the strip should show
//! happens (a fresh fetch, a window resize, a rescale).

use iced::Task;
use iced::advanced::widget::operation::{self as advanced_operation, Outcome};
use iced::advanced::widget::{Id, Operation, operate};

use super::MediaFocusDialog;
use super::message::{Message, StripMeasured};

struct Find {
    scroll_offset: f32,
    viewport_extent: f32,
    found: bool,
}

impl Operation<StripMeasured> for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<StripMeasured>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: iced::Rectangle,
        _content_bounds: iced::Rectangle,
        translation: iced::Vector,
        _state: &mut dyn advanced_operation::Scrollable,
    ) {
        if id.is_some_and(|id| *id == Id::from(MediaFocusDialog::STRIP_SCROLLABLE_ID)) {
            // The strip scrolls horizontally (`view.rs`'s own
            // `.horizontal()`) - the axis along which content can
            // exceed the viewport is `x`, not `y`.
            self.scroll_offset = translation.x;
            self.viewport_extent = bounds.width;
            self.found = true;
        }
    }

    fn finish(&self) -> Outcome<StripMeasured> {
        Outcome::Some(StripMeasured {
            scroll_offset: self.scroll_offset,
            viewport_extent: self.viewport_extent,
            found: self.found,
        })
    }
}

fn find() -> impl Operation<StripMeasured> {
    Find {
        scroll_offset: 0.0,
        viewport_extent: 0.0,
        found: false,
    }
}

/// A `Task` that measures the live tree once and resolves to
/// `Message::StripRemeasured` - batched in by every R13 trigger
/// (`SimilarMediaReady`, and the app-level callers for a window resize
/// and a rescale).
pub(super) fn task() -> Task<Message> {
    operate(find()).map(Message::StripRemeasured)
}

#[cfg(test)]
mod tests;
