use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum Message {
    ImageCellEnter(PathBuf),
    ImageSelect,
    ContextMenuOpen,
    /// T087 (RFC 054 §3.5, handoff §6.2): a single click (any cell, not
    /// only the current one) makes this item the gallery's current
    /// item - "a click sets it, and so does an arrow". A plain click
    /// otherwise does nothing of its own (double click still opens,
    /// right click still opens the menu - compatibility §12), so this
    /// is a `mouse_area::on_release`, not an `on_press` that would
    /// change what a single click already does today.
    SelectCurrent(PathBuf),
}
