//! T087 rework (review 202 R2, R3.1, R3.2, R3.6): the *second* stage of
//! the arrow/context-menu routing pipeline - `App::update`'s
//! `Message::CollectionKeyRouted`/`Message::GalleryContextMenuKeyRouted`
//! handlers - driven directly through the real, public `App::update`,
//! rather than only the pure key-table functions
//! `update/keyboard/tests.rs` already covers.
//!
//! **Why `RoutingResult` is hand-built here, not read from a live tree:**
//! `handle_key_pressed`'s own first stage reads it with
//! `operate(find_focused_collection())`, which returns a `Task` that
//! only a real, running `iced` program ever executes (the same
//! limitation `app/src/core/tests/focus_continuity_after_activation.rs`'s
//! own module doc comment documents in full, and which this module's
//! sibling `update/keyboard/tests.rs` already names for exactly this
//! pipeline). What *is* real here: `App::update`'s dispatch on
//! `result.focused`, and every collection's own `handle_*_message` it
//! calls into (`Gallery::update`'s real `move_current`, for one) - the
//! part review 202 R3.1 asks to prove "through the real routing path,
//! not just the pure key table".
//!
//! R3.1's "focus on the Similar-pairs button, the folder field, or the
//! slider" are three different controls, but from this stage's own
//! point of view they collapse to the same input: none of the four
//! collections' own ids was the one `find_focused_collection` saw
//! focused, so `result.focused` is `None` - exactly as "nothing at
//! all" is too. One case below (`focused: None`) covers all four
//! review 202 names; telling a non-collection control apart from no
//! control at all is the *first* stage's job (a straightforward,
//! already-`Accepted` `Operation` match on each known id), not this
//! one's.

use super::super::message::{FocusedCollection, RoutingResult};
use super::*;
use arama_ui_main::views::gallery;
use iced::Rectangle;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome, focusable};
use iced_test::core::{Font, Size};
use iced_test::runtime::{UserInterface, user_interface};
use std::collections::BTreeMap;
use std::path::PathBuf;

type Renderer = iced_test::renderer::Renderer;

fn build<'a>(
    element: impl Into<iced::Element<'a, Message, iced::Theme, Renderer>>,
    size: Size,
) -> (Renderer, UserInterface<'a, Message, iced::Theme, Renderer>) {
    let settings = App::settings();
    let default_font = match settings.default_font {
        Font::DEFAULT => Font::with_name("Fira Sans"),
        other => other,
    };
    for font in settings.fonts {
        iced_test::renderer::graphics::text::font_system()
            .write()
            .expect("write to font system")
            .load_font(font);
    }
    let mut renderer = iced_test::futures::futures::executor::block_on(Renderer::new(
        default_font,
        settings.default_text_size,
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create new headless renderer");
    let raw = UserInterface::build(
        element,
        size,
        user_interface::Cache::default(),
        &mut renderer,
    );
    (renderer, raw)
}

fn redraw(renderer: &mut Renderer, raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>) {
    let _ = raw.update(
        &[iced_test::core::Event::Window(
            iced_test::core::window::Event::RedrawRequested(iced_test::core::time::Instant::now()),
        )],
        iced_test::core::mouse::Cursor::Unavailable,
        renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );
}

struct FocusProbe {
    target: Id,
    found: bool,
}

impl Operation<()> for FocusProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }
    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if id.is_some_and(|id| *id == self.target) && state.is_focused() {
            self.found = true;
        }
    }
    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

/// Structural proof only (see this module's own doc comment): applies
/// `operation::focusable::focus(target)` directly and confirms it
/// landed - trusting iced's own runtime to have run the equivalent
/// `operation::focus` the real `Task` carries.
fn id_is_reachable(app: &App, target: &'static str) -> bool {
    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);
    redraw(&mut renderer, &mut raw);

    let target = Id::from(target);
    let mut focus_op = focusable::focus::<Message>(target.clone());
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut focus_op),
    );
    redraw(&mut renderer, &mut raw);

    let mut probe = FocusProbe {
        target,
        found: false,
    };
    raw.operate(&renderer, &mut probe);
    probe.found
}

/// Review 207 R2 (round 2): must be called only after the caller has
/// already taken `ARAMA_DATA_HOME_TEST_LOCK` and pointed
/// `ARAMA_DATA_HOME` at its own scratch directory - exactly like every
/// other `App::new()` call in this binary (`tests.rs`, `layout_matrix.rs`,
/// `confirm_rechecks_the_activity.rs`, `folder_tree_toggle_keeps_focus.rs`,
/// and others). This file's own five tests used to call `App::new()`
/// (via this helper) without that lock or a scratch home - unlike every
/// other such test - which let `App::new()`'s unconditional
/// settings.json/locale/theme/scale load (`app/src/core.rs:535-549`)
/// run concurrently with another test's own locked measurement window
/// and reset the process-wide theme/scale/locale out from under it.
/// That is what made `layout_matrix::settings_page`'s `ja/Light/
/// 760x520/Larger` failure look non-deterministic under `cargo test`'s
/// thread parallelism (review 207, R2 round 2): some full runs passed
/// only because this file's own unguarded `App::new()` happened not to
/// interleave with that combination's own measurement.
fn populated_gallery_app() -> App {
    let mut app = App::new().0;
    app.setup.finished = true;

    let dir = PathBuf::from("/fixture/dir");
    let mut inner = BTreeMap::new();
    for i in 0..6 {
        inner.insert(format!("f{i}"), format!("f{i}-thumb"));
    }
    let mut outer = BTreeMap::new();
    outer.insert(dir, inner);
    let _ = app.gallery.set_dir_path_thumbnail_path_map(outer, 100, 1.0);
    app
}

fn arrow_right() -> (Key, Modifiers) {
    (Key::Named(Named::ArrowRight), Modifiers::empty())
}

/// Review 202 R3.1: an arrow must change nothing, and must not even
/// reach a collection's own `handle_*_message`, when no collection
/// holds focus (see this module's own doc comment for why this one
/// case covers every non-collection control the review names).
#[test]
fn arrow_does_nothing_when_no_collection_has_focus() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("collection-key-routing-arrow-no-focus");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = populated_gallery_app();
    let before = app.gallery.current_item_path();

    let (key, modifiers) = arrow_right();
    let result = RoutingResult {
        focused: None,
        grid_width: Some(220.0),
        current_item_bounds: None,
        gallery_scroll_translation: iced::Vector::new(0.0, 0.0),
    };
    let _ = app.update(Message::CollectionKeyRouted(result, key, modifiers));

    assert_eq!(
        app.gallery.current_item_path(),
        before,
        "an arrow routed with no collection focused must not move the gallery's current \
         item"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Review 202 R3.1/R3.2: with the gallery really focused, the real
/// `handle_collection_key_routed` -> `Gallery::update` -> `move_current`
/// path really moves `current` (R3.2's "the current index is the
/// expected one" half) - the structural "focus follows" half is
/// checked afterward via `id_is_reachable`.
#[test]
fn arrow_moves_the_gallery_when_the_gallery_is_focused_and_focus_follows() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("collection-key-routing-arrow-moves");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = populated_gallery_app();
    assert_eq!(
        app.gallery.current_item_path(),
        Some(PathBuf::from("f0")),
        "sanity: the fixture gallery starts on f0"
    );

    let (key, modifiers) = arrow_right();
    let result = RoutingResult {
        focused: Some(FocusedCollection::Gallery),
        // Right/Left are column-count-independent (geometry::move_current's
        // flat +1/-1), so the exact value here is not load-bearing for
        // this test - any `Some(_)` stands in for a real measured width.
        grid_width: Some(220.0),
        current_item_bounds: None,
        gallery_scroll_translation: iced::Vector::new(0.0, 0.0),
    };
    let _ = app.update(Message::CollectionKeyRouted(result, key, modifiers));

    assert_eq!(
        app.gallery.current_item_path(),
        Some(PathBuf::from("f1")),
        "Right with the gallery focused must really move its current item (the real \
         Gallery::update path, not a hand-faked one)"
    );

    assert!(
        id_is_reachable(&app, gallery::Gallery::CURRENT_ITEM_ID),
        "the gallery's current-item id must still be a reachable focus target after \
         the move - what the real move_current's own `focus(CURRENT_ITEM_ID)` Task \
         would land on"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Review 202 R2/R3.6: Shift+F10 opens the menu for the current item,
/// at its on-screen (scroll-corrected) bounds.
#[test]
fn shift_f10_opens_the_menu_at_the_items_on_screen_bounds_when_the_gallery_is_scrolled() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("collection-key-routing-shift-f10-scrolled");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = populated_gallery_app();

    // The item's *unscrolled* bounds (what `Operation::focusable`
    // reports in iced 0.14 - review 202 R2) and a scroll translation
    // that, uncorrected, would place the menu far outside them.
    let unscrolled = Rectangle {
        x: 20.0,
        y: 500.0,
        width: 128.0,
        height: 128.0,
    };
    let translation = iced::Vector::new(0.0, 400.0);
    let result = RoutingResult {
        focused: Some(FocusedCollection::Gallery),
        grid_width: None,
        current_item_bounds: Some(unscrolled),
        gallery_scroll_translation: translation,
    };

    let _ = app.update(Message::GalleryContextMenuKeyRouted(result));

    let point = app.context_menu.point();
    let on_screen = Rectangle {
        x: unscrolled.x - translation.x,
        y: unscrolled.y - translation.y,
        width: unscrolled.width,
        height: unscrolled.height,
    };
    assert!(
        point.x >= on_screen.x && point.x <= on_screen.x + on_screen.width,
        "menu point {point:?} must be inside the item's on-screen bounds {on_screen:?}"
    );
    assert!(
        point.y >= on_screen.y && point.y <= on_screen.y + on_screen.height,
        "menu point {point:?} must be inside the item's on-screen bounds {on_screen:?}"
    );
    assert!(
        point.y < unscrolled.y,
        "the fix must not place the menu at the item's unscrolled position \
         ({unscrolled:?}) - that is exactly the bug review 202 R2 found"
    );
    assert!(app.context_menu.is_open());

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Review 202 R3.6: Shift+F10/Menu must do nothing when some other
/// control (not the gallery) has focus.
#[test]
fn shift_f10_does_nothing_when_another_control_has_focus() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("collection-key-routing-shift-f10-other-focus");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = populated_gallery_app();
    let result = RoutingResult {
        focused: Some(FocusedCollection::Tree),
        grid_width: None,
        current_item_bounds: Some(Rectangle {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        }),
        gallery_scroll_translation: iced::Vector::new(0.0, 0.0),
    };

    let _ = app.update(Message::GalleryContextMenuKeyRouted(result));

    assert!(
        !app.context_menu.is_open(),
        "Shift+F10 must not open the menu when the tree (not the gallery) has focus"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Review 202 R3.6: also nothing when no collection has focus at all.
#[test]
fn shift_f10_does_nothing_when_no_collection_has_focus() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("collection-key-routing-shift-f10-no-focus");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = populated_gallery_app();
    let result = RoutingResult {
        focused: None,
        grid_width: None,
        current_item_bounds: Some(Rectangle {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        }),
        gallery_scroll_translation: iced::Vector::new(0.0, 0.0),
    };

    let _ = app.update(Message::GalleryContextMenuKeyRouted(result));

    assert!(!app.context_menu.is_open());

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
