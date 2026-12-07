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
    FilterChanged(String),
    FilterClear,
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
}
