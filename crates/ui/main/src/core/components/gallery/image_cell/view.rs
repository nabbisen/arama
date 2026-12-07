use iced::{
    Element,
    widget::{image, mouse_area},
};
use image::Handle;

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
        let handle = Handle::from_path(&self.thumbnail_path);

        let content = mouse_area(
            image(handle)
                .width(self.thumbnail_size)
                .height(self.thumbnail_size)
                .content_fit(iced::ContentFit::Cover),
        )
        .on_enter(Message::ImageCellEnter(self.path.clone()))
        .on_release(Message::SelectCurrent(self.path.clone()))
        .on_double_click(Message::ImageSelect)
        .on_right_press(Message::ContextMenuOpen)
        .interaction(iced::mouse::Interaction::Pointer);

        content.into()
    }
}
