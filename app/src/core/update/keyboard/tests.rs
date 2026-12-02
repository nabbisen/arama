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
