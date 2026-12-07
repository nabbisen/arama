use std::path::PathBuf;

use iced::Point;

pub mod message;
mod placement;
mod update;
mod view;

#[derive(Clone, Debug)]
pub enum ContextMenuState {
    ImageCell(PathBuf),
    None,
}

#[derive(Clone, Debug)]
pub struct ContextMenu {
    pub state: ContextMenuState,
    point: Point,
    thumbnail_size: u16,
    /// T087 rework (review 202 R2): set only by [`Self::open_via_keyboard`],
    /// when Shift+F10/Menu opened this menu for the gallery's current item,
    /// so closing it (`close`) must return focus there (RFC 054 §3.3). A
    /// right click opening the same menu (`open_via_mouse`) never touches
    /// keyboard focus in the first place, and must not acquire it only on
    /// close.
    opened_via_keyboard: bool,
}

impl ContextMenu {
    pub fn new(point: Point, thumbnail_size: u16) -> Self {
        Self {
            state: ContextMenuState::None,
            point,
            thumbnail_size,
            opened_via_keyboard: false,
        }
    }

    pub fn update_point(&mut self, point: Point) {
        self.point = point;
    }

    /// The point the menu is (or would be) drawn at - an absolute,
    /// top-left offset (`view.rs`'s own `space().height(point.y)`/
    /// `space().width(point.x)`). `pub` (not test-only): a read-only
    /// mirror of the already-`pub` `update_point` setter.
    pub fn point(&self) -> Point {
        self.point
    }

    /// Returns `true` when a context menu item is actively shown.
    /// Used by `App::view` to decide whether to populate snora's
    /// `context_menu` slot (and therefore activate the dismissal backdrop).
    pub fn is_open(&self) -> bool {
        !matches!(self.state, ContextMenuState::None)
    }

    /// T087 rework (review 202 R2): opens the menu for `path` at
    /// `point` (the current gallery item's own, on-screen bounds -
    /// `app/src/core/update/keyboard.rs`'s `handle_gallery_context_menu_
    /// key_routed`), recording that this is the keyboard path.
    pub fn open_via_keyboard(&mut self, path: PathBuf, point: Point) {
        self.point = point;
        self.state = ContextMenuState::ImageCell(path);
        self.opened_via_keyboard = true;
    }

    /// The mouse path (a right click) - never the keyboard flag, since
    /// a right click does not move keyboard focus in the first place
    /// (`app/src/core/update/component.rs`'s `ContextMenuOpen`).
    pub fn open_via_mouse(&mut self, path: PathBuf) {
        self.state = ContextMenuState::ImageCell(path);
        self.opened_via_keyboard = false;
    }

    /// Closes the menu, however it closes (Escape, a backdrop click, or
    /// toggling it from a second right click) - returns whether it was
    /// the keyboard path, so the caller knows to return focus to the
    /// gallery's current item (RFC 054 §3.3; review 202 R2).
    pub fn close(&mut self) -> bool {
        let restore_gallery_focus = self.opened_via_keyboard && self.is_open();
        self.state = ContextMenuState::None;
        self.opened_via_keyboard = false;
        restore_gallery_focus
    }
}

#[cfg(test)]
mod tests;
