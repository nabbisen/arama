//! T110 (review 209 round 3, R12/R13): a real, on-demand measurement of
//! this list's own scrollable (`SimilarPairsDialog::SCROLLABLE_ID`),
//! along its vertical scroll axis - the same `iced::advanced::widget::
//! operate` primitive, and the same reasoning, as `crate::dialog::
//! media_focus_dialog::remeasure` (the strip's own equivalent in this
//! crate) and `crate::core::views::gallery::remeasure` (the main
//! crate's gallery).
//!
//! **Why this exists at all (R12):** `self.last_viewport` only updates
//! when a real `on_scroll` fires, and `on_scroll` never fires for a
//! list that fits entirely inside its own scrollable
//! (`iced_widget-0.14.0/src/scrollable.rs:1586`'s own `notify_viewport`
//! returns `false` on its very first line whenever the content is no
//! larger than the scrollable's own bounds). A directory with few
//! enough similar pairs to fit on screen - the common case - therefore
//! never received a single `Scrolled`, so nothing but the current pair
//! was ever requested. This module's `task` sidesteps that entirely: it
//! is not an event, it is a *question*, asked of the real tree whenever
//! anything that might change what should be visible happens (a fresh
//! scan, a window resize, a rescale).

use iced::Task;
use iced::advanced::widget::operation::{self as advanced_operation, Outcome};
use iced::advanced::widget::{Id, Operation, operate};

use super::SimilarPairsDialog;
use super::message::{Measured, Message};

struct Find {
    scroll_offset: f32,
    viewport_extent: f32,
    found: bool,
}

impl Operation<Measured> for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Measured>)) {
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
        if id.is_some_and(|id| *id == Id::from(SimilarPairsDialog::SCROLLABLE_ID)) {
            self.scroll_offset = translation.y;
            self.viewport_extent = bounds.height;
            self.found = true;
        }
    }

    fn finish(&self) -> Outcome<Measured> {
        Outcome::Some(Measured {
            scroll_offset: self.scroll_offset,
            viewport_extent: self.viewport_extent,
            found: self.found,
        })
    }
}

fn find() -> impl Operation<Measured> {
    Find {
        scroll_offset: 0.0,
        viewport_extent: 0.0,
        found: false,
    }
}

/// A `Task` that measures the live tree once and resolves to
/// `Message::Remeasured` - batched in by every R13 trigger
/// (`EmbeddingsReady`, and the app-level callers for a window resize
/// and a rescale).
pub(super) fn task() -> Task<Message> {
    operate(find()).map(Message::Remeasured)
}

#[cfg(test)]
mod tests;
