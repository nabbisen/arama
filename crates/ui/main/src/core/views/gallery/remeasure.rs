//! T110 (review 209 round 3, R12/R13): a real, on-demand measurement of
//! the grid's own width (`Gallery::GRID_WIDTH_SENSOR_ID`) and the
//! scrollable's own on-screen bounds and scroll offset
//! (`Gallery::SCROLLABLE_ID`), read straight from the live widget tree
//! with `iced::advanced::widget::operate` - the same primitive `app/
//! src/core/update/keyboard.rs`'s own `find_focused_collection` already
//! uses to read the grid's width for the arrow-key math, extended here
//! to also read the scrollable's own bounds, which `find_focused_
//! collection` never needed (its own `translation` read was only ever
//! used to adjust the context-menu anchor, not to know the viewport's
//! own size).
//!
//! **Why this exists at all (R12):** `self.last_viewport` only updates
//! when a real `on_scroll` fires, and `on_scroll` never fires for a
//! list that fits entirely inside its scrollable - `iced_widget-0.14.0/
//! src/scrollable.rs:1586`'s own `notify_viewport` returns `false` on
//! its very first line whenever the content is no larger than the
//! scrollable's own bounds. A gallery with few enough files to fit on
//! screen (the common case for a new or small library) therefore never
//! received a single `on_scroll`, so nothing but the current item was
//! ever requested (review 209 round 3's own finding, from this task's
//! own real-window captures). This module's `measure` sidesteps that
//! entirely: it is not an event, it is a *question*, asked of the real
//! tree whenever anything that might change what should be visible
//! happens (`update.rs`'s own doc comment on `refresh_visible` names
//! the five triggers).

use iced::Task;
use iced::advanced::widget::operation::{self as advanced_operation, Outcome};
use iced::advanced::widget::{Id, Operation, operate};

use super::Gallery;
use super::message::{Measured, Message};

struct Find {
    grid_width: Option<f32>,
    scroll_offset: f32,
    viewport_extent: f32,
    found: bool,
}

impl Operation<Measured> for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Measured>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: iced::Rectangle) {
        if id.is_some_and(|id| *id == Id::from(Gallery::GRID_WIDTH_SENSOR_ID)) {
            self.grid_width = Some(bounds.width);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: iced::Rectangle,
        _content_bounds: iced::Rectangle,
        translation: iced::Vector,
        _state: &mut dyn advanced_operation::Scrollable,
    ) {
        if id.is_some_and(|id| *id == Id::from(Gallery::SCROLLABLE_ID)) {
            self.scroll_offset = translation.y;
            self.viewport_extent = bounds.height;
            self.found = true;
        }
    }

    fn finish(&self) -> Outcome<Measured> {
        Outcome::Some(Measured {
            grid_width: self.grid_width,
            scroll_offset: self.scroll_offset,
            viewport_extent: self.viewport_extent,
            found: self.found,
        })
    }
}

fn find() -> impl Operation<Measured> {
    Find {
        grid_width: None,
        scroll_offset: 0.0,
        viewport_extent: 0.0,
        found: false,
    }
}

/// A `Task` that measures the live tree once and resolves to
/// `Message::Remeasured` - batched in by every R13 trigger
/// (`Gallery::refresh_visible`, `FilterChanged`/`FilterClear`, and the
/// app-level callers for the thumbnail-size slider, a window resize and
/// a rescale).
pub(super) fn task(thumbnail_size: u16, window_scale_factor: f32) -> Task<Message> {
    operate(find()).map(move |measured| Message::Remeasured {
        measured,
        thumbnail_size,
        window_scale_factor,
    })
}

#[cfg(test)]
mod tests;
