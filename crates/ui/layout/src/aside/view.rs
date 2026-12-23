use iced::{
    Element, Length,
    widget::{Id, column, container, scrollable},
};

use super::{
    Aside, SCROLLABLE_ID, TREE_CONTROL_ID,
    message::{Internal, Message},
};

impl Aside {
    pub fn view(&self) -> Element<'_, Message> {
        // T087 (RFC 054 §3.5, handoff §6.5): one `snora::design::control`
        // around the whole tree - the single Tab stop. `snora::Control`
        // (the `design`-path wrapper arama depends on) does not expose
        // `on_key` - that is `snora_interaction::Control`'s own, "not
        // offered through `snora`'s own `Control`" by its own docs
        // (RFC-134 ruling 1) - so Up/Down/Home/End/Left/Right and
        // Shift+ variants cannot be answered from inside this view at
        // all. They are routed app-side instead, the same as the
        // gallery/similar-pairs/media-strip collections: the app's
        // keyboard routing finds whether `TREE_CONTROL_ID` is focused
        // and, if so, hands the raw key straight to
        // `DirectoryTree::handle_key` (see
        // `app/src/core/update/keyboard.rs`). Enter/Space are the one
        // exception `on_press` *can* carry - resolved to
        // `Internal::TreeConfirm` (see its doc comment for the
        // Enter/Space ambiguity that carries).
        //
        // A row's own click is still answered by the row itself, not
        // by this wrapper: `DirectoryTree::view` captures the press on
        // its own row widgets before it ever reaches the control's
        // surface, the same "inner capture wins" rule the gallery's
        // `ImageCell` and the similar-pairs/media-strip items rely on.
        // `tree_wrapper_row_click_does_not_press_wrapper` (tests.rs)
        // proves it headlessly.
        let tree_control = snora::design::control(
            &arama_theme::tokens(),
            self.tree
                .view(|e| Message::Internal(Internal::TreeEvent(e))),
            arama_theme::direction(),
        )
        .id(TREE_CONTROL_ID)
        .on_press(Message::Internal(Internal::TreeConfirm))
        // T102 §6.11: a wrapper that must keep its content's size - it
        // wraps the whole tree, never just the current row, so there is
        // no "current item" of its own to jump; never disabled (it
        // always carries `on_press` above), so no slash is ever drawn
        // across it and no room for one is needed either way.
        .mark_alone()
        .padding([arama_theme::scaled(5.0), arama_theme::scaled(0.0)]);

        // Wrap in a named scrollable so `finish_expand` can snap
        // the viewport to the selected row via `operation::snap_to`.
        let tree = scrollable(container(tree_control))
            .id(Id::new(SCROLLABLE_ID))
            .width(Length::Fill)
            .height(Length::Fill);

        column![tree]
            .width(Length::FillPortion(1))
            .height(Length::Fill)
            .spacing(5)
            .into()
    }
}
