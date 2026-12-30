use arama_ui_widgets::media_preview::PreviewResult;
use iced::Size;
use std::path::PathBuf;

use crate::components::gallery::image_cell;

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
    /// T110 (review 209 round 4, R18): the filter changes which entries
    /// are visible - `window_scale_factor` rides along so `reconcile`
    /// can compute `side_px` without a second, separately threaded
    /// argument. No `thumbnail_size` any more: `side_px` now comes from
    /// a cell's own reported size (`CellInView`/`CellResized`), not
    /// from this setting directly.
    FilterChanged {
        filter: String,
        window_scale_factor: f32,
    },
    FilterClear {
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
    },
    /// Enter (or Space) on the current item: opens it, the same as a
    /// double click.
    Activate,
    /// T110 (handoff §6.2, R9): a cell's preview finished decoding (or
    /// turned out unavailable, cancelled, or unchanged) - routed to the
    /// gallery's own `PreviewStore::apply_result`.
    PreviewResult(PreviewResult),
    /// T110 (review 209 round 4, R18): the outer sensor's `on_show` - a
    /// cell came within the prefetch margin (`media_preview::
    /// MARGIN_ANTICIPATE_PX`) of the viewport, whether or not it is
    /// strictly on screen.
    CellNear(PathBuf, f32),
    /// The outer sensor's `on_hide` - a cell left the prefetch margin.
    CellFar(PathBuf, f32),
    /// T110 (review 209 round 4, R18): the inner sensor's `on_show` - a
    /// cell is now strictly on screen, with its real rendered size
    /// (`side_px`'s source, handoff §6.4).
    CellInView(PathBuf, Size, f32),
    /// The inner sensor's `on_hide` - a cell left the screen entirely.
    CellOutOfView(PathBuf, f32),
    /// The inner sensor's `on_resize` - a cell already on screen
    /// changed size (the thumbnail-size slider, most commonly).
    CellResized(PathBuf, Size, f32),
    /// T110 (review 209 round 4, R18): the window's scale factor
    /// changed with nothing else about the layout moving - no sensor
    /// fires for this on its own (a cell's logical bounds are
    /// unchanged), so `App` dispatches this explicitly
    /// (`Message::WindowScaleFactorChanged`) to ask the in-view set
    /// again at the new physical size.
    Rescaled(f32),
}
