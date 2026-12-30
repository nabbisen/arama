use arama_ui_widgets::media_preview::PreviewResult;

use crate::components::gallery::image_cell;

/// T110 (review 209 round 3, R12/R13): what `super::remeasure::measure`
/// reads straight off the live widget tree, via `iced::widget::operate`,
/// namely the grid's own current width (`GRID_WIDTH_SENSOR_ID`) and the
/// scrollable's own current on-screen bounds and scroll offset
/// (`SCROLLABLE_ID`). This is a real measurement, not a cached guess:
/// unlike `self.last_viewport` (which only updates when a real
/// `on_scroll` fires, and `on_scroll` never fires at all for a list
/// that fits on screen - `iced_widget-0.14.0/src/scrollable.rs:1586`'s
/// `notify_viewport`'s own first line), this is read fresh every time
/// it is asked for, so it is correct even before the first scroll and
/// after a resize that changes the scrollable's own size without
/// moving any content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    pub grid_width: Option<f32>,
    pub scroll_offset: f32,
    pub viewport_extent: f32,
    pub found: bool,
}

/// T087 (RFC 054 §3.5, handoff §6.2): the moves the gallery's current
/// item answers while its control holds focus - ← → by one, ↑ ↓ by a
/// row (`geometry::grid_geometry`'s own `columns`), Home/End to the
/// ends. Clamped, never wrapping (handoff §10).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

#[derive(Debug, Clone)]
pub enum Message {
    ImageCellMessage(image_cell::message::Message),
    CursorExit,
    /// T110 (review 209 round 3, R13): the filter changes which entries
    /// are visible, so what should be requested can change too -
    /// `thumbnail_size`/`window_scale_factor` ride along the same way
    /// `Scrolled`'s do, so `update.rs` can remeasure and re-request
    /// without a second, separately threaded argument.
    FilterChanged {
        filter: String,
        thumbnail_size: u16,
        window_scale_factor: f32,
    },
    FilterClear {
        thumbnail_size: u16,
        window_scale_factor: f32,
    },
    /// T087: an arrow key, routed here only while the gallery's current
    /// item holds focus (`app/src/core/update/keyboard.rs` checks this
    /// before sending it - handoff §10: "no arrow handling that does
    /// not check focus first"). `available_width` is the width
    /// `GRID_WIDTH_SENSOR_ID` was last measured at and `thumbnail_size`
    /// is the footer's current slider value - both read by the router
    /// from the live tree/state, not cached a second time here.
    Move {
        mv: Move,
        available_width: f32,
        thumbnail_size: u16,
        /// T110 (handoff §6.1, R9): so a Home/End/arrow move that lands
        /// on an item outside the last known viewport can still ask for
        /// that item's preview at the right physical-pixel size
        /// (`media_preview::side_px`), the same as a real scroll would.
        window_scale_factor: f32,
    },
    /// Enter (or Space) on the current item: opens it, the same as a
    /// double click.
    Activate,
    /// T110 (handoff §6.4, R9): the grid's scrollable reported a new
    /// viewport - built in `view.rs`'s own `on_scroll`, carrying
    /// `thumbnail_size` and `window_scale_factor` along with it so
    /// `update.rs` can recompute what is wanted without either being
    /// passed as a second, separate argument.
    Scrolled {
        viewport: iced::widget::scrollable::Viewport,
        thumbnail_size: u16,
        window_scale_factor: f32,
    },
    /// T110 (handoff §6.2, R9): a cell's preview finished decoding (or
    /// turned out unavailable, cancelled, or unchanged) - routed to the
    /// gallery's own `PreviewStore::apply_result`.
    PreviewResult(PreviewResult),
    /// T110 (review 209 round 3, R12/R13): a fresh, real measurement of
    /// the grid's width and the scrollable's own bounds/offset arrived
    /// (`super::remeasure::measure`) - this is what actually fixes R12
    /// (a list that fits on screen never got an `on_scroll`, so without
    /// this nothing but the current item was ever requested) and what
    /// every R13 trigger (a map rebuild, the filter, the thumbnail-size
    /// slider, a window resize, a rescale) asks for, instead of trusting
    /// a `last_viewport` that trigger may itself have made stale.
    Remeasured {
        measured: Measured,
        thumbnail_size: u16,
        window_scale_factor: f32,
    },
}
