//! T087 rework (review 202 R3.5): the tree's own keys actually reach
//! `DirectoryTree::handle_key` through `Aside::handle_key` - not just
//! that the method exists and compiles, but that an arrow, with the
//! tree "focused" (the caller's own concern - `app/src/core/update/
//! keyboard.rs` only calls this once it already knows `TREE_CONTROL_ID`
//! holds focus), really does move the tree's own selection.

use iced::keyboard::{Key, Modifiers, key::Named};
use iced_swdir_tree::DirectoryTreeEvent;

use super::Aside;

/// A freshly built `Aside` starts with nothing selected at all - the
/// one row that exists without any async load (the filesystem root)
/// has never been touched.
#[test]
fn a_fresh_tree_starts_with_nothing_selected() {
    let aside = Aside::new(false);
    assert!(aside.tree.selected_path().is_none());
}

/// Review 202 R3.5: "an arrow with the tree focused actually moves the
/// tree's selection" - `handle_key` must produce a real `Selected`
/// event (not `None`), and applying it must really change
/// `selected_path()` from nothing to something.
#[test]
fn an_arrow_reaches_handle_key_and_moves_the_trees_selection() {
    let mut aside = Aside::new(false);

    let event = aside
        .handle_key(&Key::Named(Named::ArrowDown), Modifiers::empty())
        .expect(
            "an arrow with the tree focused must reach handle_key and produce an event, \
             not None",
        );
    assert!(
        matches!(event, DirectoryTreeEvent::Selected(_, _, _)),
        "ArrowDown must select a row, got {event:?}"
    );

    let _ = aside.tree.update(event);
    assert!(
        aside.tree.selected_path().is_some(),
        "applying the event returned by handle_key must actually move the tree's own \
         selection, not merely describe it"
    );
}

/// Home/End are also in `is_collection_navigation_key`'s own set
/// (`app/src/core/update/keyboard.rs`) - a quick cross-check that
/// they too reach `handle_key` (not only the arrows above).
#[test]
fn home_and_end_also_reach_handle_key() {
    let aside = Aside::new(false);
    assert!(
        aside
            .handle_key(&Key::Named(Named::Home), Modifiers::empty())
            .is_some()
    );
    assert!(
        aside
            .handle_key(&Key::Named(Named::End), Modifiers::empty())
            .is_some()
    );
}

/// A key the tree does not map (handoff §14; `DirectoryTree::handle_key`
/// itself decides this - `Aside::handle_key` only forwards) must come
/// back `None`, so the caller's own `Internal::TreeEvent` dispatch has
/// nothing to route for it.
#[test]
fn an_unmapped_key_reaches_handle_key_and_comes_back_none() {
    let aside = Aside::new(false);
    assert!(
        aside
            .handle_key(&Key::Character("a".into()), Modifiers::empty())
            .is_none()
    );
}
