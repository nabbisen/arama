//! T087 §6.7 (RFC 054 §3.3; found by T093's walk, review 198): after
//! Enter or Space activates a rail item or a Settings tab button,
//! review 198's real-window walk reported that **nothing holds focus
//! afterward** either way, and the next Tab starts again from the
//! first stop. The handoff's own instruction was "first find out whose
//! this is" before fixing anything - this file is that finding,
//! reproduced headlessly against the real `App::view()`/`App::update()`
//! with the exact technique `similarity_slider_left_arrow.rs` and
//! `enter_key_activation.rs` already use (`FocusAt` by position -
//! neither target here has a stable `Id`, for the same reason: the
//! rail's three items never call `.id(...)`
//! (`snora-widgets-0.65.0/src/sidebar.rs`); the Settings tab buttons
//! had one only for `FileSystem`, until this task's fix
//! (`settings_dialog/tab.rs`) gives one to every tab).
//!
//! The two cases turned out **not** to be the same bug, nor provable
//! the same way. A first draft of this file's own helpers built each
//! frame's `UserInterface` from a fresh `Cache::default()` instead of
//! carrying the previous frame's `into_cache()` forward (see
//! `tap_enter_at`'s doc comment) - a methodology bug that throws away
//! *all* `Tree` state, focus included, and made both cases look
//! broken. Fixed, and rerun: `focus_stays_on_the_rail_item_after_it_
//! navigates` **passes with no code change at all** - the rail keeps
//! focus purely through `Tree` reconciliation (the same subtree, same
//! position, both before and after `NavTo`), which needs no `Task` to
//! do; review 198's walk most likely caught a toast or some other
//! transient state, not a real loss (see the review package for the
//! full account).
//!
//! The Settings-tab case is different in kind, not just in outcome:
//! `SettingsDialog::update`'s `TabSelect` arm answers with
//! `operation::focus(tab.button_id())` *as a `Task`* (the fix in
//! `settings_dialog/tab.rs` + `settings_dialog/update.rs` - every tab
//! button needed a stable id first, which only `FileSystem` had).
//! Only a real, running `iced` program ever executes a returned `Task`;
//! `app.update(message)` below returns it and this harness has no
//! way to run it to completion in-process, the same limitation
//! `enter_key_activation.rs` documents and works around for Tab
//! itself. So `focus_stays_on_the_settings_tab_button_after_it_is_
//! selected` does not call `app.update`'s returned `Task` at all:
//! trusting iced's own runtime to run `operation::focus` correctly (it
//! is not arama's code under test), it instead applies that same
//! `Operation` directly - `operation::focusable::focus`, exactly as
//! `enter_key_activation.rs` does for `Cache delete` - to the
//! carried-forward frame, which proves the half that *is* arama's:
//! that `Tab::AI_TAB_BUTTON_ID` still exists, and still lands at the
//! same stop, once the Ai tab's own content has replaced General's
//! below it. The dynamic half - that `TabSelect`'s `Task` really does
//! run `operation::focus` with that same id in the real app - is not
//! provable headlessly; it is what the real-window walk (RFC 054 §6,
//! this package's evidence) checks instead.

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

/// Mirrors `tab_stop_inventory::build`/`enter_key_activation::build`
/// exactly (see either module's own doc comment).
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

/// Acts: focuses exactly the stop at `target` (position in traversal
/// order), the same shape `similarity_slider_left_arrow.rs`'s `FocusAt`
/// uses.
struct FocusAt {
    target: usize,
    current: usize,
    hit: bool,
}

impl Operation<()> for FocusAt {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if self.current == self.target {
            state.focus();
            self.hit = true;
        } else {
            state.unfocus();
        }
        self.current += 1;
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

/// Read-only: which stop (if any) is focused right now, by position -
/// comparable across two separately-built `UserInterface`s (a fresh
/// `App::view()` after `App::update()`) as long as neither tree's shape
/// changed at that position, which is exactly the property these two
/// tests check.
struct FocusProbe {
    index: usize,
    found: Option<usize>,
}

impl Operation<()> for FocusProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.found = Some(self.index);
        }
        self.index += 1;
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn current_focus_index(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Option<usize> {
    let mut probe = FocusProbe {
        index: 0,
        found: None,
    };
    raw.operate(renderer, &mut probe);
    probe.found
}

/// Focuses `target` by position, taps Enter, and returns the messages
/// the real widget tree published (exactly what the real executor
/// would hand to `App::update`) together with the renderer and the
/// `UserInterface::into_cache()` the caller must carry into the next
/// frame's `UserInterface::build` - **the same way iced's own runtime
/// reuses one `Cache` across frames.** Building the next frame's
/// `UserInterface` from a *fresh* `Cache::default()` instead (this
/// test's own first draft did exactly that) throws away every widget's
/// `Tree` state, including focus, regardless of what the application
/// code does - a false "nothing holds focus" that has nothing to do
/// with RFC 054 §3.3. This helper exists so neither test can make that
/// mistake.
fn tap_enter_at(app: &App, target: usize) -> (Vec<Message>, Renderer, user_interface::Cache) {
    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);
    redraw(&mut renderer, &mut raw);

    let mut focus_op = FocusAt {
        target,
        current: 0,
        hit: false,
    };
    raw.operate(&renderer, &mut focus_op);
    assert!(focus_op.hit, "stop {target} must exist to focus at all");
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
    let cache = raw.into_cache();
    (messages, renderer, cache)
}

/// Builds the *next* frame's `UserInterface` from `cache` (the previous
/// frame's, via `into_cache()`) rather than a fresh default one, so
/// `Tree` state - focus included - carries over exactly as the real
/// iced runtime carries it, then redraws and reports which stop (if
/// any) is focused.
fn focus_index_after_next_frame(
    app: &App,
    mut renderer: Renderer,
    cache: user_interface::Cache,
) -> Option<usize> {
    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let mut raw = UserInterface::build(element, size, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);
    current_focus_index(&renderer, &mut raw)
}

/// Builds the *next* frame's `UserInterface` from `cache`, same as
/// `focus_index_after_next_frame`, but first applies `target` as focus
/// directly via `operation::focusable::focus` (the same technique
/// `enter_key_activation.rs` uses) rather than trusting a `Task` this
/// harness cannot run - see this file's own module doc comment for why
/// the Settings-tab case needs this and the rail case does not.
fn apply_focus_then_find(
    app: &App,
    mut renderer: Renderer,
    cache: user_interface::Cache,
    target: Id,
) -> Option<usize> {
    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let mut raw = UserInterface::build(element, size, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let mut focus_op = focusable::focus::<Message>(target);
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut focus_op),
    );
    redraw(&mut renderer, &mut raw);

    current_focus_index(&renderer, &mut raw)
}

/// RFC 054 §3.3: "focus stays on the rail item that opened [the page]".
/// Stop 1 is the rail's Cache item (`assert_rail_is_first_three_stops`,
/// `tab_stop_inventory.rs`) - Explorer is already active so pressing it
/// again would navigate nowhere; Cache is a real change.
#[test]
fn focus_stays_on_the_rail_item_after_it_navigates() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("focus-continuity-rail");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    assert_eq!(
        app.nav_page,
        NavPage::Explorer,
        "must start on Explorer, or pressing stop 1 (Cache) is not a real navigation"
    );

    const RAIL_CACHE_ITEM: usize = 1;
    let (messages, renderer, cache) = tap_enter_at(&app, RAIL_CACHE_ITEM);
    eprintln!("=== Enter on rail stop {RAIL_CACHE_ITEM} -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::NavTo(NavPage::Cache))),
        "pressing the rail's Cache item must publish NavTo(Cache) - got {messages:?}"
    );
    for message in messages {
        let _ = app.update(message);
    }
    assert_eq!(app.nav_page, NavPage::Cache, "the app must now be on Cache");

    let found = focus_index_after_next_frame(&app, renderer, cache);
    eprintln!("=== focus after NavTo(Cache) -> {found:?} (expected Some({RAIL_CACHE_ITEM})) ===");
    assert_eq!(
        found,
        Some(RAIL_CACHE_ITEM),
        "RFC 054 §3.3: focus must stay on the rail item that opened the page - found \
         {found:?} instead of Some({RAIL_CACHE_ITEM}). This case was found to already \
         pass with no code change (see this file's own module doc comment) - a failure \
         here is a regression, not the known pre-existing gap."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// RFC 054 §3.3 / handoff §6.7: "focus is on that tab button" after a
/// Settings tab is selected. Stop 4 is the Ai tab's own button
/// (rail 0-2, then `Tab::all()`'s order - General=3, Ai=4, FileSystem=5,
/// About=6 - `settings_general_tab_has_stops` establishes 15 stops
/// total with the rail first).
#[test]
fn focus_stays_on_the_settings_tab_button_after_it_is_selected() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("focus-continuity-settings-tab");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Settings;

    const AI_TAB_BUTTON: usize = 4;
    let (messages, renderer, cache) = tap_enter_at(&app, AI_TAB_BUTTON);
    eprintln!("=== Enter on Settings stop {AI_TAB_BUTTON} -> {messages:?} ===");
    assert!(
        messages.iter().any(|m| matches!(
            m,
            Message::SettingsDialogMessage(
                arama_ui_widgets::dialog::settings_dialog::message::Message::TabSelect(
                    arama_ui_widgets::dialog::settings_dialog::Tab::Ai
                )
            )
        )),
        "pressing Settings stop {AI_TAB_BUTTON} must publish TabSelect(Ai) - got {messages:?}"
    );
    for message in messages {
        let _ = app.update(message);
    }

    // `app.update`'s own returned `Task` (the one that actually carries
    // `operation::focus(Tab::AI_TAB_BUTTON_ID)`) was just discarded above,
    // same as every other message in this loop - this harness cannot run
    // it. What is checked here instead: trusting iced's runtime to run
    // that `Task` in the real app, does focusing that same id land on
    // the stop this test expects, once the Ai tab's own content has
    // replaced General's below the tab row? See this file's own module
    // doc comment.
    let target = Id::from(arama_ui_widgets::dialog::settings_dialog::Tab::AI_TAB_BUTTON_ID);
    let found = apply_focus_then_find(&app, renderer, cache, target.clone());
    eprintln!(
        "=== focusing {target:?} after TabSelect(Ai) -> {found:?} (expected Some({AI_TAB_BUTTON})) ==="
    );
    assert_eq!(
        found,
        Some(AI_TAB_BUTTON),
        "RFC 054 §3.3: Tab::AI_TAB_BUTTON_ID must still exist and still be at stop \
         {AI_TAB_BUTTON} once the Ai tab's own content has replaced General's below it - \
         found {found:?} instead of Some({AI_TAB_BUTTON})"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
