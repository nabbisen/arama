use arama_ui_layout::aside;
use arama_ui_main::views::gallery::{self, Gallery};
use arama_ui_widgets::dialog::{media_focus_dialog, similar_pairs_dialog};
use iced::Task;
use iced::advanced::widget::operation::{self as advanced_operation, Outcome};
use iced::advanced::widget::{Id, Operation, operate};
use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use iced::{Rectangle, Vector};
use snora::focus::Cycle;

use super::super::{
    App,
    message::{FocusedCollection, Message, RoutingResult},
};

/// What a key press means, independent of any widget tree (RFC 054 §3.1).
/// Exists only because `snora::keyboard::traverse`/`focus_zone` return an
/// opaque `Task`, so a routing decision cannot be asserted by calling them
/// directly - this is the pure half, tested without constructing an `App`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyRoute {
    /// Tab / Shift+Tab: move between the controls that can take focus.
    Traverse,
    /// F6 / Shift+F6: move focus into the next/previous region.
    Zone(Cycle),
}

/// Plain Tab or Shift+Tab only - not `Ctrl+Tab`, `Alt+Tab` or `Logo+Tab`,
/// which mean other things (switching tabs, switching windows) and must
/// fall through rather than move focus. Mirrors the gate
/// `snora::keyboard::traverse` applies internally; duplicated here only
/// because that gate is not otherwise observable (`traverse` returns an
/// opaque `Task`, not a reason).
fn is_plain_tab(key: &Key, modifiers: Modifiers) -> bool {
    *key == Key::Named(Named::Tab) && !modifiers.control() && !modifiers.alt() && !modifiers.logo()
}

/// Tab is tested first, then F6 (RFC 054 §3.1, §6.2) - the two never
/// overlap, but the order matches the handoff's own description and
/// `handle_key_pressed`'s dispatch below.
pub(crate) fn route_key(key: &Key, modifiers: Modifiers) -> Option<KeyRoute> {
    if is_plain_tab(key, modifiers) {
        return Some(KeyRoute::Traverse);
    }
    snora::keyboard::cycle_zones(key.clone(), modifiers).map(KeyRoute::Zone)
}

/// T087 (RFC 054 §3.5, handoff §6.2-§6.5): the keys any of the four
/// collections answer while their own control holds focus - gated here
/// so every *other* key press (letters, function keys, modified arrows)
/// skips the `Operation` below entirely rather than running it on every
/// keystroke. `Escape` is included only for the tree, whose own
/// `handle_key` uses it to cancel an in-flight drag - everything else
/// unbound at that point already falls through to snora's own
/// `on_close_modals`/`on_close_menus` handling, untouched by this gate.
fn is_collection_navigation_key(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(
            Named::ArrowUp
                | Named::ArrowDown
                | Named::ArrowLeft
                | Named::ArrowRight
                | Named::Home
                | Named::End
                | Named::Escape
        )
    )
}

/// Plain, or Shift-held only - never Ctrl/Alt/Logo, which mean something
/// else system-wide (the tree's own Shift+arrow range-extend is the one
/// place Shift itself is meaningful; Gallery/SimilarPairs/MediaStrip
/// never look at `modifiers` at all, so this gate is what keeps e.g.
/// Ctrl+Right from being misread as a plain move there).
fn is_plain_or_shift(modifiers: Modifiers) -> bool {
    !modifiers.control() && !modifiers.alt() && !modifiers.logo()
}

fn gallery_move_for_key(key: &Key, modifiers: Modifiers) -> Option<gallery::message::Move> {
    use gallery::message::Move;
    if !is_plain_or_shift(modifiers) || modifiers.shift() {
        return None;
    }
    match key {
        Key::Named(Named::ArrowLeft) => Some(Move::Left),
        Key::Named(Named::ArrowRight) => Some(Move::Right),
        Key::Named(Named::ArrowUp) => Some(Move::Up),
        Key::Named(Named::ArrowDown) => Some(Move::Down),
        Key::Named(Named::Home) => Some(Move::Home),
        Key::Named(Named::End) => Some(Move::End),
        _ => None,
    }
}

fn similar_pairs_move_for_key(
    key: &Key,
    modifiers: Modifiers,
) -> Option<similar_pairs_dialog::message::Move> {
    use similar_pairs_dialog::message::Move;
    if !is_plain_or_shift(modifiers) || modifiers.shift() {
        return None;
    }
    match key {
        Key::Named(Named::ArrowUp) => Some(Move::Up),
        Key::Named(Named::ArrowDown) => Some(Move::Down),
        _ => None,
    }
}

fn media_strip_move_for_key(
    key: &Key,
    modifiers: Modifiers,
) -> Option<media_focus_dialog::message::Move> {
    use media_focus_dialog::message::Move;
    if !is_plain_or_shift(modifiers) || modifiers.shift() {
        return None;
    }
    match key {
        Key::Named(Named::ArrowLeft) => Some(Move::Left),
        Key::Named(Named::ArrowRight) => Some(Move::Right),
        _ => None,
    }
}

/// T087 (handoff §6.6): Shift+F10 or the dedicated Menu/Apps key -
/// the two standard "open the context menu from the keyboard" bindings
/// (the same pair Windows and most desktop toolkits bind) - while the
/// gallery's current item holds focus.
fn is_context_menu_key(key: &Key, modifiers: Modifiers) -> bool {
    match key {
        Key::Named(Named::ContextMenu) => true,
        Key::Named(Named::F10) => modifiers.shift() && !modifiers.control() && !modifiers.alt(),
        _ => false,
    }
}

/// T087 (handoff §6.2-§6.6): reads, in one pass over the live tree,
/// which of the four collections' own roving-focus id (if any) is
/// currently focused, the width `GRID_WIDTH_SENSOR_ID` was last
/// measured at (only `Gallery`'s arrow math needs it), and the current
/// gallery item's own bounds (only the context-menu key needs it, §6.6,
/// captured unconditionally regardless of focus, since whether to
/// *act* on it is `handle_gallery_context_menu_key_routed`'s own
/// decision, not this read's). `container`/`focusable` are the two
/// `Operation` hooks that matter here: every widget with an id reports
/// itself through one or the other as `operate()` walks the tree
/// (`Gallery::view`'s own doc comment names this as the one place
/// either value is read).
fn find_focused_collection() -> impl Operation<RoutingResult> {
    struct Find {
        focused: Option<FocusedCollection>,
        grid_width: Option<f32>,
        current_item_bounds: Option<Rectangle>,
        // T087 rework (review 202 R2): the gallery's own scrollable
        // reports its translation through `Operation::scrollable`,
        // never through `Operation::focusable` - read here, in the
        // same pass, so `current_item_bounds` can be turned into the
        // item's real on-screen bounds without a second `Operation`.
        gallery_scroll_translation: Vector,
    }

    impl Operation<RoutingResult> for Find {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<RoutingResult>)) {
            operate(self);
        }

        fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
            if id.is_some_and(|id| *id == Id::from(Gallery::GRID_WIDTH_SENSOR_ID)) {
                self.grid_width = Some(bounds.width);
            }
        }

        // T087 rework (review 202 R2): called before `focusable` ever
        // sees the gallery's current item - the item is a descendant
        // of this same scrollable, and `iced_widget::scrollable::
        // Scrollable::operate` always calls `operation.scrollable(..)`
        // before recursing into its content (`iced_widget-0.14.2/src/
        // scrollable.rs:536-548`) - so this translation is always
        // known by the time `focusable` below runs.
        fn scrollable(
            &mut self,
            id: Option<&Id>,
            _bounds: Rectangle,
            _content_bounds: Rectangle,
            translation: Vector,
            _state: &mut dyn advanced_operation::Scrollable,
        ) {
            if id.is_some_and(|id| *id == Id::from(Gallery::SCROLLABLE_ID)) {
                self.gallery_scroll_translation = translation;
            }
        }

        fn focusable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            state: &mut dyn advanced_operation::Focusable,
        ) {
            if id.is_some_and(|id| *id == Id::from(Gallery::CURRENT_ITEM_ID)) {
                self.current_item_bounds = Some(bounds);
            }

            if !state.is_focused() {
                return;
            }
            let Some(id) = id else {
                return;
            };
            if *id == Id::from(Gallery::CURRENT_ITEM_ID) {
                self.focused = Some(FocusedCollection::Gallery);
            } else if *id == Id::from(similar_pairs_dialog::SimilarPairsDialog::CURRENT_PAIR_ID) {
                self.focused = Some(FocusedCollection::SimilarPairs);
            } else if *id == Id::from(media_focus_dialog::MediaFocusDialog::CURRENT_STRIP_ITEM_ID) {
                self.focused = Some(FocusedCollection::MediaStrip);
            } else if *id == Id::from(aside::TREE_CONTROL_ID) {
                self.focused = Some(FocusedCollection::Tree);
            }
        }

        fn finish(&self) -> Outcome<RoutingResult> {
            Outcome::Some(RoutingResult {
                focused: self.focused,
                grid_width: self.grid_width,
                current_item_bounds: self.current_item_bounds,
                gallery_scroll_translation: self.gallery_scroll_translation,
            })
        }
    }

    Find {
        focused: None,
        grid_width: None,
        current_item_bounds: None,
        gallery_scroll_translation: Vector::new(0.0, 0.0),
    }
}

impl App {
    /// RFC 054 §3.1: routes Tab/Shift+Tab to `snora::keyboard::traverse`
    /// and F6/Shift+F6 to `snora::keyboard::focus_zone`. arama keeps no
    /// zone state and passes no modal/menu flags: snora already contains
    /// focus to an open dialog, sheet or menu-with-backdrop on its own
    /// (RFC 054 §2, "Containment in a dialog"), so there is nothing
    /// special to do here while one is open. T087: a key none of that
    /// claims, but that one of the four collections might (checked by
    /// `is_collection_navigation_key` first, so every other key still
    /// returns `Task::none()` exactly as before this task).
    pub(super) fn handle_key_pressed(&mut self, key: Key, modifiers: Modifiers) -> Task<Message> {
        match route_key(&key, modifiers) {
            Some(KeyRoute::Traverse) => {
                snora::keyboard::traverse(key, modifiers).unwrap_or_else(Task::none)
            }
            Some(KeyRoute::Zone(cycle)) => snora::keyboard::focus_zone(cycle),
            None if is_collection_navigation_key(&key) => operate(find_focused_collection())
                .map(move |result| Message::CollectionKeyRouted(result, key.clone(), modifiers)),
            // T087 (handoff §6.6): Shift+F10/Menu - same `Operation`,
            // read for the current item's own bounds this time rather
            // than which collection holds focus (though that is checked
            // too, before anything opens - see the handler).
            None if is_context_menu_key(&key, modifiers) => {
                operate(find_focused_collection()).map(Message::GalleryContextMenuKeyRouted)
            }
            None => Task::none(),
        }
    }

    /// T087 (handoff §6.6): Shift+F10/Menu opens the gallery's existing
    /// context menu (the same one a right click on a hovered cell
    /// already opens - `ContextMenuState::ImageCell`) at the current
    /// item's own bounds, read by the one `Operation` this task already
    /// has (`find_focused_collection`) rather than a second one of its
    /// own. Gated on the gallery's current item actually holding focus -
    /// pressing this key while, say, a Settings control is focused must
    /// not reach across the app and open a menu over an unrelated
    /// screen.
    ///
    /// T087 rework (review 202 R2): `result.current_item_bounds` is the
    /// item's **unscrolled** bounds - once the gallery is scrolled, the
    /// menu must open at the item's real, on-screen position, which is
    /// `current_item_bounds` minus `gallery_scroll_translation` (both
    /// read in the same `Operation` pass - see `RoutingResult`'s own
    /// doc comment).
    pub(super) fn handle_gallery_context_menu_key_routed(
        &mut self,
        result: RoutingResult,
    ) -> Task<Message> {
        if result.focused != Some(FocusedCollection::Gallery) {
            return Task::none();
        }
        let Some(bounds) = result.current_item_bounds else {
            return Task::none();
        };
        let Some(path) = self.gallery.current_item_path() else {
            return Task::none();
        };
        let translation = result.gallery_scroll_translation;
        let on_screen_x = bounds.x - translation.x;
        let on_screen_y = bounds.y - translation.y;
        // T087 rework (review 202 round 2, R9): anchored at the item's
        // own top-left corner, inset by one `xs` token from each edge -
        // not the item's bottom edge (`r2-menu-after-real-scroll.png`
        // showed that opening downward from the bottom edge can run the
        // menu off the window). `ContextMenu::view`'s `Placed` widget
        // (`crates/ui/widgets/src/context_menu/placement.rs`) takes it
        // from here: it measures the real window and the real menu
        // content and opens up/left instead, on whichever axis this
        // anchor does not fit, so this is only ever the *preferred*
        // corner, not the final one - the same anchor a right click
        // supplies through `open_via_mouse`'s own point (wherever the
        // cursor was), handled by the identical placement logic.
        let xs = arama_theme::tokens().spacing.xs;
        self.context_menu
            .open_via_keyboard(path, iced::Point::new(on_screen_x + xs, on_screen_y + xs));
        Task::none()
    }

    /// T087 (handoff §6.2-§6.5): now that `find_focused_collection` has
    /// said which collection (if any) holds focus, decide what the key
    /// means *for that one* and dispatch it through the same
    /// `handle_*_message` every other message from that collection
    /// already goes through - never a second, parallel update path.
    pub(super) fn handle_collection_key_routed(
        &mut self,
        result: RoutingResult,
        key: Key,
        modifiers: Modifiers,
    ) -> Task<Message> {
        match result.focused {
            None => Task::none(),
            Some(FocusedCollection::Gallery) => {
                let Some(available_width) = result.grid_width else {
                    return Task::none();
                };
                let Some(mv) = gallery_move_for_key(&key, modifiers) else {
                    return Task::none();
                };
                self.handle_gallery_message(gallery::message::Message::Move {
                    mv,
                    available_width,
                    thumbnail_size: self.settings.thumbnail_size,
                    window_scale_factor: self.window_scale_factor,
                })
            }
            Some(FocusedCollection::SimilarPairs) => {
                let Some(mv) = similar_pairs_move_for_key(&key, modifiers) else {
                    return Task::none();
                };
                self.handle_similar_pairs_dialog_message(
                    similar_pairs_dialog::message::Message::Move(mv),
                )
            }
            Some(FocusedCollection::MediaStrip) => {
                let Some(mv) = media_strip_move_for_key(&key, modifiers) else {
                    return Task::none();
                };
                self.handle_media_focus_dialog_message(media_focus_dialog::message::Message::Move(
                    mv,
                ))
            }
            Some(FocusedCollection::Tree) => match self.aside.handle_key(&key, modifiers) {
                Some(event) => self.handle_aside_message(aside::message::Message::Internal(
                    aside::message::Internal::TreeEvent(event),
                )),
                None => Task::none(),
            },
        }
    }
}

#[cfg(test)]
mod tests;
