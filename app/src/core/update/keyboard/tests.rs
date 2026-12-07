use super::*;

const TAB: Key = Key::Named(Named::Tab);
const F6: Key = Key::Named(Named::F6);

#[test]
fn plain_tab_routes_to_traverse() {
    assert_eq!(
        route_key(&TAB, Modifiers::empty()),
        Some(KeyRoute::Traverse)
    );
}

#[test]
fn shift_tab_also_routes_to_traverse() {
    assert_eq!(route_key(&TAB, Modifiers::SHIFT), Some(KeyRoute::Traverse));
}

#[test]
fn ctrl_tab_alt_tab_and_logo_tab_are_not_tab() {
    for modifiers in [Modifiers::CTRL, Modifiers::ALT, Modifiers::LOGO] {
        assert_eq!(
            route_key(&TAB, modifiers),
            None,
            "Tab with {modifiers:?} must not route to Traverse"
        );
    }
}

#[test]
fn plain_f6_routes_to_zone_forward() {
    assert_eq!(
        route_key(&F6, Modifiers::empty()),
        Some(KeyRoute::Zone(Cycle::Forward))
    );
}

#[test]
fn shift_f6_routes_to_zone_backward() {
    assert_eq!(
        route_key(&F6, Modifiers::SHIFT),
        Some(KeyRoute::Zone(Cycle::Backward))
    );
}

#[test]
fn other_keys_route_nowhere() {
    assert_eq!(
        route_key(&Key::Named(Named::Enter), Modifiers::empty()),
        None
    );
    assert_eq!(
        route_key(&Key::Named(Named::Escape), Modifiers::empty()),
        None
    );
    assert_eq!(
        route_key(&Key::Character("a".into()), Modifiers::empty()),
        None
    );
}

// --- T087 (RFC 054 §3.5, handoff §6.2-§6.6): the pure key-classifying
// halves of this module's collection/context-menu routing. As
// `route_key`'s own tests above: the `Task`-returning halves
// (`handle_key_pressed`'s dispatch, `handle_collection_key_routed`,
// `handle_gallery_context_menu_key_routed`) have no in-process
// replacement - `operate()`'s `Task` is only ever driven by a real,
// running `iced` program (the exact reason Tier 2's F6 test was removed
// under T085, `tests.rs`'s own comment above it explains why in full);
// what is testable in-process is covered here, and the rest by the
// real-window walk (RFC 054 §6, this package's evidence). ---

#[test]
fn arrows_home_end_and_escape_are_collection_navigation_keys() {
    for key in [
        Key::Named(Named::ArrowUp),
        Key::Named(Named::ArrowDown),
        Key::Named(Named::ArrowLeft),
        Key::Named(Named::ArrowRight),
        Key::Named(Named::Home),
        Key::Named(Named::End),
        Key::Named(Named::Escape),
    ] {
        assert!(
            is_collection_navigation_key(&key),
            "{key:?} must be a collection navigation key"
        );
    }
}

#[test]
fn tab_enter_and_character_keys_are_not_collection_navigation_keys() {
    for key in [
        Key::Named(Named::Tab),
        Key::Named(Named::Enter),
        Key::Named(Named::F6),
        Key::Character("a".into()),
    ] {
        assert!(
            !is_collection_navigation_key(&key),
            "{key:?} must not be a collection navigation key"
        );
    }
}

#[test]
fn shift_f10_and_the_menu_key_are_context_menu_keys() {
    assert!(is_context_menu_key(
        &Key::Named(Named::F10),
        Modifiers::SHIFT
    ));
    assert!(is_context_menu_key(
        &Key::Named(Named::ContextMenu),
        Modifiers::empty()
    ));
}

#[test]
fn plain_f10_and_ctrl_or_alt_shift_f10_are_not_context_menu_keys() {
    assert!(
        !is_context_menu_key(&Key::Named(Named::F10), Modifiers::empty()),
        "F10 alone must not open the context menu - only Shift+F10"
    );
    assert!(!is_context_menu_key(
        &Key::Named(Named::F10),
        Modifiers::SHIFT | Modifiers::CTRL
    ));
    assert!(!is_context_menu_key(
        &Key::Named(Named::F10),
        Modifiers::SHIFT | Modifiers::ALT
    ));
}

#[test]
fn gallery_move_for_key_maps_the_arrow_table() {
    use gallery::message::Move;
    let plain = Modifiers::empty();
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowLeft), plain),
        Some(Move::Left)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowRight), plain),
        Some(Move::Right)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowUp), plain),
        Some(Move::Up)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowDown), plain),
        Some(Move::Down)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::Home), plain),
        Some(Move::Home)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::End), plain),
        Some(Move::End)
    );
}

#[test]
fn gallery_move_for_key_ignores_modified_arrows_and_other_keys() {
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowLeft), Modifiers::CTRL),
        None
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowLeft), Modifiers::SHIFT),
        None,
        "the gallery has no Shift+arrow meaning of its own"
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::Escape), Modifiers::empty()),
        None
    );
}

#[test]
fn similar_pairs_move_for_key_maps_only_up_and_down() {
    use similar_pairs_dialog::message::Move;
    let plain = Modifiers::empty();
    assert_eq!(
        similar_pairs_move_for_key(&Key::Named(Named::ArrowUp), plain),
        Some(Move::Up)
    );
    assert_eq!(
        similar_pairs_move_for_key(&Key::Named(Named::ArrowDown), plain),
        Some(Move::Down)
    );
    assert_eq!(
        similar_pairs_move_for_key(&Key::Named(Named::ArrowLeft), plain),
        None,
        "the pairs list is one column - Left/Right have no meaning there"
    );
    assert_eq!(
        similar_pairs_move_for_key(&Key::Named(Named::ArrowUp), Modifiers::CTRL),
        None
    );
}

#[test]
fn media_strip_move_for_key_maps_only_left_and_right() {
    use media_focus_dialog::message::Move;
    let plain = Modifiers::empty();
    assert_eq!(
        media_strip_move_for_key(&Key::Named(Named::ArrowLeft), plain),
        Some(Move::Left)
    );
    assert_eq!(
        media_strip_move_for_key(&Key::Named(Named::ArrowRight), plain),
        Some(Move::Right)
    );
    assert_eq!(
        media_strip_move_for_key(&Key::Named(Named::ArrowUp), plain),
        None,
        "the strip is one row - Up/Down have no meaning there"
    );
    assert_eq!(
        media_strip_move_for_key(&Key::Named(Named::ArrowLeft), Modifiers::ALT),
        None
    );
}
