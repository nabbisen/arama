//! T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`, handoff T105
//! §6.1, §7): T103 round 3's real-window walk (review 204) found that
//! Enter on the Explorer's folder-tree toggle (next to the folder
//! field) opens the tree and leaves **nothing focused** - the ring is
//! gone, and a second Enter does nothing because nothing is focused to
//! receive it. The cause: the button declared neither `keeps_focus` nor
//! an id, so when opening the tree added a new Tab stop right after it
//! (the tree's own `aside::TREE_CONTROL_ID`, T087), snora could not tell
//! a disclosure (the button stays, something appears after it) from a
//! replacement (the button itself goes), and dropped focus entirely.
//!
//! Technique: `focus_continuity_after_activation.rs`'s own
//! (`tap_enter_at`/the carried-forward `Cache`) adapted to focus **by
//! id** rather than by position (`operation::focusable::focus`, the
//! same primitive `enter_key_activation.rs` already uses for `Cache
//! delete`) - the toggle's id is stable across both of its own states
//! (open/closed), unlike a position, which the handoff's own
//! prohibited-shortcuts list (§10) forbids relying on anyway. Reading
//! focus after each next frame with **nothing applied by hand**: if the
//! second Enter's press is never even published (because nothing was
//! focused to receive it, the real-window symptom), `messages` for that
//! press comes back empty - which is itself proof of the bug, not an
//! error in this test.
//!
//! Run first against unmodified `main` (`view.rs` without
//! `.keeps_focus(Self::FOLDER_TREE_TOGGLE_ID)`, the only line this task
//! changes here) to confirm it fails: see the review package's evidence
//! for the exact failure message.

use super::*;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome, focusable};
use iced_test::core::{Font, Size};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

type Renderer = iced_test::renderer::Renderer;

/// Mirrors `tab_stop_inventory::build`/`focus_continuity_after_
/// activation::build` exactly (see either module's own doc comment).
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

/// Read-only: the `Id` of whichever focus target (if any) currently
/// holds focus - unlike `focus_continuity_after_activation.rs`'s own
/// `FocusProbe` (by position), this compares by id, since the toggle's
/// id is stable across both of its states and a position is exactly
/// what handoff §10 forbids relying on.
struct FocusedId {
    found: Option<Id>,
}

impl Operation<()> for FocusedId {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.found = id.cloned();
        }
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn focused_id(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Option<Id> {
    let mut probe = FocusedId { found: None };
    raw.operate(renderer, &mut probe);
    probe.found
}

#[test]
fn folder_tree_toggle_keeps_focus_across_two_presses() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("folder-tree-toggle-keeps-focus");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    assert!(!app.aside_open, "the tree must start closed");

    let toggle_id = Id::from(App::FOLDER_TREE_TOGGLE_ID);
    let size = Size::new(1280.0, 720.0);

    // ── First Enter: opens the tree ─────────────────────────────────
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);
    redraw(&mut renderer, &mut raw);

    let mut focus_op = focusable::focus::<Message>(toggle_id.clone());
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut focus_op),
    );
    redraw(&mut renderer, &mut raw);

    let mut messages = Vec::new();
    let _ = raw.update(
        &[
            press_key(Key::Named(Named::Enter), None),
            release_key(Key::Named(Named::Enter)),
        ],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut messages,
    );
    eprintln!("=== first Enter on the folder-tree toggle -> {messages:?} ===");
    assert!(
        messages.iter().any(|m| matches!(m, Message::ToggleAside)),
        "pressing the focused folder-tree toggle must publish ToggleAside - got {messages:?}"
    );
    let cache = raw.into_cache();
    for message in messages {
        let _ = app.update(message);
    }
    assert!(
        app.aside_open,
        "the tree must be open after the first Enter"
    );

    // Next frame, built from the carried-forward cache, nothing applied
    // by hand - exactly `focus_continuity_after_activation.rs`'s own
    // technique, generalized to read focus by id.
    let element = app.view();
    let mut raw = UserInterface::build(element, size, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);
    let found_after_open = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus after the tree opens, nothing applied -> {found_after_open:?} (expected \
         Some({toggle_id:?})) ==="
    );
    assert_eq!(
        found_after_open,
        Some(toggle_id.clone()),
        "T105 (snora 0.69 `Control::keeps_focus`): the folder-tree toggle is a disclosure \
         (it stays; the tree's own Tab stop appears after it) and must keep focus once the \
         tree has opened, with nothing applied by hand. Found {found_after_open:?} instead \
         of Some({toggle_id:?}) - this is exactly T103 round 3's real-window finding \
         (review 204): opening the tree drops focus entirely."
    );

    // ── Second Enter: closes the tree, pressed directly on whatever is
    // currently focused (no explicit re-focus-by-id) - if focus was
    // genuinely lost above, this press lands on nothing and publishes
    // no message at all, which is itself the real-window symptom
    // ("a second Enter does nothing").
    let mut messages = Vec::new();
    let _ = raw.update(
        &[
            press_key(Key::Named(Named::Enter), None),
            release_key(Key::Named(Named::Enter)),
        ],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut messages,
    );
    eprintln!("=== second Enter on the folder-tree toggle -> {messages:?} ===");
    assert!(
        messages.iter().any(|m| matches!(m, Message::ToggleAside)),
        "a second Enter on the folder-tree toggle must publish ToggleAside again - got \
         {messages:?} (empty here means nothing was focused to receive the key, the real- \
         window symptom T103 round 3 found)"
    );
    let cache = raw.into_cache();
    for message in messages {
        let _ = app.update(message);
    }
    assert!(
        !app.aside_open,
        "the tree must be closed again after the second Enter"
    );

    let element = app.view();
    let mut raw = UserInterface::build(element, size, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);
    let found_after_close = focused_id(&renderer, &mut raw);
    eprintln!(
        "=== focus after the tree closes again, nothing applied -> {found_after_close:?} \
         (expected Some({toggle_id:?})) ==="
    );
    assert_eq!(
        found_after_close,
        Some(toggle_id),
        "the folder-tree toggle must still keep focus once the tree has closed again, with \
         nothing applied by hand. Found {found_after_close:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
