//! T087 rework (review 202 R2): whether a close must return focus to
//! the gallery's current item (RFC 054 §3.3) depends only on *how the
//! menu was opened* - these are the pure, in-process tests for that
//! bookkeeping. The dynamic half - that `app/src/core/update/ui.rs`'s
//! `handle_close_menus` actually turns `close()`'s `true` into a
//! `Task` that really runs `operation::focus` - has the same
//! in-process limitation already documented for the rail/Settings-tab
//! case (`app/src/core/tests/focus_continuity_after_activation.rs`'s
//! own module doc comment): only a real, running `iced` program
//! executes a returned `Task`. That half is the real-window walk's
//! concern (RFC 054 §6, review 202 R6).

use std::path::PathBuf;

use iced::Point;

use super::{ContextMenu, ContextMenuState};

fn menu() -> ContextMenu {
    ContextMenu::new(Point::ORIGIN, 128)
}

#[test]
fn a_new_menu_is_closed() {
    assert!(!menu().is_open());
}

#[test]
fn opening_via_keyboard_sets_the_state_and_point() {
    let mut menu = menu();
    let path = PathBuf::from("/fixture/a.jpg");
    menu.open_via_keyboard(path.clone(), Point::new(10.0, 20.0));

    assert!(menu.is_open());
    assert!(matches!(menu.state, ContextMenuState::ImageCell(ref p) if *p == path));
    assert_eq!(menu.point(), Point::new(10.0, 20.0));
}

#[test]
fn opening_via_mouse_sets_the_state_but_not_the_point() {
    // The mouse path never calls `update_point` itself (the point
    // tracks the cursor separately, via `handle_cursor_move`) - this
    // test only pins that `open_via_mouse` does not also move it.
    let mut menu = menu();
    menu.update_point(Point::new(5.0, 5.0));
    let path = PathBuf::from("/fixture/b.jpg");
    menu.open_via_mouse(path.clone());

    assert!(menu.is_open());
    assert!(matches!(menu.state, ContextMenuState::ImageCell(ref p) if *p == path));
    assert_eq!(menu.point(), Point::new(5.0, 5.0));
}

/// Review 202 R2: closing a **keyboard-opened** menu must tell its
/// caller to return focus to the gallery's current item.
#[test]
fn closing_a_keyboard_opened_menu_reports_that_focus_must_return() {
    let mut menu = menu();
    menu.open_via_keyboard(PathBuf::from("/fixture/a.jpg"), Point::ORIGIN);

    assert!(
        menu.close(),
        "closing a Shift+F10/Menu-opened menu must report true (restore focus)"
    );
    assert!(!menu.is_open());
}

/// A right-click-opened menu never had keyboard focus to begin with -
/// closing it must not claim it.
#[test]
fn closing_a_mouse_opened_menu_does_not_report_a_focus_restore() {
    let mut menu = menu();
    menu.open_via_mouse(PathBuf::from("/fixture/a.jpg"));

    assert!(
        !menu.close(),
        "closing a right-click-opened menu must report false (no focus restore)"
    );
}

#[test]
fn closing_an_already_closed_menu_does_not_report_a_focus_restore() {
    let mut menu = menu();
    assert!(!menu.close());
}

/// Opening again after a close starts from a clean slate - the
/// keyboard flag from a previous keyboard-open must not leak into a
/// later mouse-open of the same `ContextMenu` instance.
#[test]
fn the_keyboard_flag_does_not_leak_across_a_close_and_reopen() {
    let mut menu = menu();
    menu.open_via_keyboard(PathBuf::from("/fixture/a.jpg"), Point::ORIGIN);
    assert!(menu.close());

    menu.open_via_mouse(PathBuf::from("/fixture/b.jpg"));
    assert!(
        !menu.close(),
        "a later mouse-open must not inherit the earlier keyboard flag"
    );
}
