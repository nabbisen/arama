use arama_ui_widgets::media_preview;
use iced::{Element, widget::mouse_area};

use super::{ImageCell, message::Message};

impl ImageCell {
    /// T087 (RFC 054 §3.5, handoff §6.2): every cell, current or not,
    /// gets `on_release` - a single click sets this item as the
    /// gallery's current one ("a click sets it, and so does an arrow").
    /// `gallery/view.rs` wraps only the *current* cell's returned
    /// element in one `snora::design::control` (the gallery's single
    /// roving Tab stop, `Gallery::CURRENT_ITEM_ID`); every other cell
    /// stays exactly this `mouse_area`, so Tab's cost stays one stop per
    /// gallery whatever the library's size (RFC 048).
    ///
    /// That control's own `on_press` must not be the *open* message:
    /// snora's `Control` answers a pointer click and Enter/Space the
    /// same way (confirmed by reading `snora-interaction-0.65.0/src/
    /// control.rs`'s `update`), so giving it `ImageSelect` would make a
    /// single click on the current cell open it - which no cell does
    /// today (compatibility §12: only a double click opens). This
    /// `on_release` answering the click first (and capturing the event)
    /// is what keeps the control's own `on_press` reachable by Enter
    /// and Space only in practice; `gallery/view.rs`'s own doc comment
    /// has the rest of this reasoning, including why Enter's `Activate`
    /// is a *gallery*-level message, not an `ImageCellMessage`.
    // 'static lifetime against borrow checker in chunk()...map() list operation
    pub fn view(self) -> Element<'static, Message> {
        // T110 (handoff §6.1, §6.5, R9): arama decodes this cell's
        // thumbnail itself, off the UI thread (the gallery's own
        // `PreviewStore`, `gallery/view.rs`) - no `Handle::from_path`
        // here any more, so a missing or damaged thumbnail says *No
        // preview* instead of crashing the software renderer (upstream
        // iced #3554 item 2) or drawing nothing.
        let image_or_words = media_preview::view::compact(&self.preview, self.thumbnail_size);

        let content = mouse_area(image_or_words)
            .on_enter(Message::ImageCellEnter(self.path.clone()))
            .on_release(Message::SelectCurrent(self.path.clone()))
            .on_double_click(Message::ImageSelect)
            .on_right_press(Message::ContextMenuOpen)
            .interaction(iced::mouse::Interaction::Pointer);

        content.into()
    }
}
