//! T087 rework (review 202 round 2, R9): "open the menu for the
//! bottom-right item of a gallery that fills the window, by keyboard
//! and by pointer. The menu's bounds are inside the window." - driven
//! through the real, production `ContextMenu::view()` (which now
//! builds on [`super::Placed`]) and iced's own real layout engine, the
//! same lightweight technique `crates/ui/main/src/core/views/gallery/
//! view/tests.rs` already uses for the gallery's own agreement test:
//! `element.as_widget_mut().layout(..)` directly, no full
//! `UserInterface`, no renderer-less guessing.

use std::path::PathBuf;

use iced::Point;
use iced_test::core::layout::Limits;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Tree;
use iced_test::core::{Font, Layout, Rectangle, Size};

use super::super::ContextMenu;

type Renderer = iced_test::renderer::Renderer;

fn headless_renderer() -> Renderer {
    // `ICED_TEST_BACKEND` (`.cargo/config.toml`: tiny-skia), so this runs on
    // the same renderer on every machine; with `None`, iced tries wgpu first.
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

/// Lays `menu.view()` out inside a window of `window` size, through
/// iced's real layout engine, and returns the one child `Placed` laid
/// out (the menu's own content) - its bounds are what review 202 R9
/// asks to check against the window.
fn menu_bounds(menu: &ContextMenu, window: Size, renderer: &Renderer) -> Rectangle {
    let mut element = menu.view();
    let mut tree = Tree::new(element.as_widget());
    let limits = Limits::new(Size::ZERO, window);
    let node = element.as_widget_mut().layout(&mut tree, renderer, &limits);
    let root = Layout::new(&node);
    root.children()
        .next()
        .expect("an open ContextMenu's Placed widget always has exactly one child layout")
        .bounds()
}

fn assert_inside_window(bounds: Rectangle, window: Size, how: &str) {
    assert!(
        bounds.x >= 0.0 && bounds.y >= 0.0,
        "{how}: menu bounds {bounds:?} must not open off the top/left edge of the window \
         {window:?}"
    );
    assert!(
        bounds.x + bounds.width <= window.width + 0.01,
        "{how}: menu bounds {bounds:?} must fit inside the window's width ({} px) - this is \
         exactly review 202 R2's `r2-menu-after-real-scroll.png` bug (the menu cut off by the \
         window edge), now checked for every edge",
        window.width
    );
    assert!(
        bounds.y + bounds.height <= window.height + 0.01,
        "{how}: menu bounds {bounds:?} must fit inside the window's height ({} px)",
        window.height
    );
}

/// Review 202 R9's own worked example: the bottom-right item of a
/// gallery that fills the window, opened by keyboard (Shift+F10/Menu).
#[test]
fn keyboard_opened_menu_for_the_bottom_right_item_stays_inside_the_window() {
    let renderer = headless_renderer();
    let window = Size::new(1280.0, 720.0);
    let mut menu = ContextMenu::new(Point::ORIGIN, 128);
    // The anchor `handle_gallery_context_menu_key_routed` would compute
    // for an item whose own bottom-right corner is the window's own
    // bottom-right corner - the worst case for "does it fit".
    menu.open_via_keyboard(
        PathBuf::from("/fixture/bottom-right.jpg"),
        Point::new(window.width - 4.0, window.height - 4.0),
    );

    let bounds = menu_bounds(&menu, window, &renderer);
    assert_inside_window(bounds, window, "keyboard-opened, bottom-right anchor");
    // Flipped on both axes, since the preferred (down-right) placement
    // does not fit either one: the menu's own top-left corner must now
    // be *before* the anchor on both axes.
    assert!(
        bounds.x < window.width - 4.0,
        "bounds {bounds:?} should have flipped left of the anchor"
    );
    assert!(
        bounds.y < window.height - 4.0,
        "bounds {bounds:?} should have flipped above the anchor"
    );
}

/// The same worked example, opened by a right click instead (`open_via_
/// mouse`/`update_point`, the mouse path's own way of setting `point`).
/// `Placed`'s placement logic does not know or care which path set the
/// anchor - this proves that is really true in the production `view()`
/// path, not just in `Placed`'s own unit tests.
#[test]
fn mouse_opened_menu_for_the_bottom_right_item_stays_inside_the_window() {
    let renderer = headless_renderer();
    let window = Size::new(1280.0, 720.0);
    let mut menu = ContextMenu::new(Point::ORIGIN, 128);
    menu.update_point(Point::new(window.width - 4.0, window.height - 4.0));
    menu.open_via_mouse(PathBuf::from("/fixture/bottom-right.jpg"));

    let bounds = menu_bounds(&menu, window, &renderer);
    assert_inside_window(bounds, window, "mouse-opened, bottom-right anchor");
}

/// Regression: an anchor that already fits (the ordinary case, most of
/// the time) must still open down-and-right, unflipped, exactly where
/// `ContextMenu`'s `point` says.
#[test]
fn menu_near_the_top_left_corner_opens_down_and_right_unflipped() {
    let renderer = headless_renderer();
    let window = Size::new(1280.0, 720.0);
    let mut menu = ContextMenu::new(Point::ORIGIN, 128);
    menu.open_via_keyboard(
        PathBuf::from("/fixture/top-left.jpg"),
        Point::new(50.0, 50.0),
    );

    let bounds = menu_bounds(&menu, window, &renderer);
    assert_eq!(bounds.x, 50.0, "an anchor that fits must not be moved");
    assert_eq!(bounds.y, 50.0, "an anchor that fits must not be moved");
    assert_inside_window(bounds, window, "top-left anchor, unflipped");
}

/// Each axis is decided independently: an anchor near the bottom edge
/// but away from the right edge must flip vertically only, keeping its
/// preferred horizontal position.
#[test]
fn an_anchor_near_only_the_bottom_edge_flips_only_that_axis() {
    let renderer = headless_renderer();
    let window = Size::new(1280.0, 720.0);
    let mut menu = ContextMenu::new(Point::ORIGIN, 128);
    menu.open_via_keyboard(
        PathBuf::from("/fixture/bottom-middle.jpg"),
        Point::new(50.0, window.height - 4.0),
    );

    let bounds = menu_bounds(&menu, window, &renderer);
    assert_eq!(
        bounds.x, 50.0,
        "the horizontal anchor fit and must be left exactly where it was"
    );
    assert!(
        bounds.y < window.height - 4.0,
        "the vertical anchor did not fit and must have flipped above it"
    );
    assert_inside_window(bounds, window, "bottom-edge-only anchor");
}
