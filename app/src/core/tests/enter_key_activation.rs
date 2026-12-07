//! Review 198 (T093 rework), item 1: real-window evidence found Return
//! on a focused rail item or tab button changing nothing, while Space
//! works - but snora's own `design::control` (`snora-interaction-0.65.0/
//! src/press.rs`'s `is_press`, `control.rs:703-726`) handles Enter the
//! same as Space, with no Ctrl/Alt/Logo modifier. So either the harness
//! never delivers a real Enter keysym, or something in arama's own tree
//! swallows it first. This answers the headless half of that question,
//! directly against arama's real `App::view()`.
//!
//! Technique: the same `Operation`-based construction T086's own
//! `tab_stop_inventory.rs` uses to build a real `UserInterface` from
//! `App::view()` (`build()`, duplicated here rather than shared - that
//! module's copy is private, and this file additionally drives a real
//! keyboard event through the built interface afterward, which that
//! module has no reason to do). Focus is set directly with
//! `iced::widget::operation::focus`, not by actually pressing Tab -
//! `iced_test::Simulator` has no way to run the `Task`/`Operation` a
//! real Tab press would produce to completion in-process (see
//! `tier_2_f6_moves_focus_zone_through_real_app_update`'s removal note
//! in `tests.rs`), so this only works at all against a target with a
//! stable `Id`. `Cache delete`
//! (`FileSystemSettings::CACHE_DELETE_BUTTON_ID`) is exactly that, and
//! is built the same way every T086 conversion target is
//! (`snora::design::control`, no Ctrl/Alt/Logo involved) - so a finding
//! here generalizes to the rail items and tab buttons review 198 is
//! actually asking about, which have no stable `Id` to target this way.

use super::*;
use iced::keyboard::{Key, key::Named};
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, focusable};
use iced_test::core::{Font, Size};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

type Renderer = iced_test::renderer::Renderer;

/// Mirrors `tab_stop_inventory::build` exactly (see that module's own
/// doc comment for where this construction comes from).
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

/// One redraw pass - layout must run before `operate()`/a keyboard event
/// sees real bounds and real widget state (same requirement
/// `tab_stop_inventory::tab_order` documents).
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

/// Builds `app.view()` fresh, focuses `target` directly (bypassing Tab),
/// taps `key` once (press then release), and returns whatever app-level
/// `Message`s the widget tree itself published - exactly what a real
/// `App::update` would have been handed by the real executor.
fn tap_key_while_focused(app: &App, target: Id, key: Key) -> Vec<Message> {
    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);
    redraw(&mut renderer, &mut raw);

    let mut focus_op = focusable::focus::<Message>(target);
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut focus_op),
    );
    redraw(&mut renderer, &mut raw);

    let mut messages = Vec::new();
    let _ = raw.update(
        &[press_key(key.clone(), None), release_key(key)],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut messages,
    );
    messages
}

#[test]
fn enter_activates_a_focused_design_control_same_as_space_cache_delete() {
    use arama_ui_widgets::dialog::settings_dialog;

    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("enter-vs-space-cache-delete");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.nav_page = NavPage::Settings;
    let _ = app
        .settings_page
        .update(settings_dialog::message::Message::TabSelect(
            settings_dialog::Tab::FileSystem,
        ));
    assert!(
        app.settings_page
            .file_system_cache_delete_enabled(app.cache_activity_blocker()),
        "a fresh scratch profile's cache dir already exists (App::new() creates it up \
         front) - Cache delete must be enabled here, or this test is pressing a disabled \
         control and both halves below would read as a false negative"
    );

    let target = Id::from(settings_dialog::FileSystemSettings::CACHE_DELETE_BUTTON_ID);
    // Confirmed empirically (first run of this test, Space half): the
    // button's own `file_system_settings::message::Message::
    // CacheDeleteRequested` (view.rs's on_press) arrives wrapped as
    // `settings_dialog::message::Message::FileSystemSettingsTabMessage(..)`
    // - `settings_dialog::message::Message`'s own flat
    // `CacheDeleteRequested` variant (update.rs:110-112) is a different,
    // internally-constructed message, not what this button's view sends.
    // The inner `file_system_settings::message::Message` type is not
    // nameable from outside `arama-ui-widgets` (`tab` is a private
    // module there, re-exporting only `FileSystemSettings`/`Tab`
    // themselves, not their message types) - matched as `_` for that
    // reason, not for lack of precision: with exactly one button
    // focused and pressed per call, `FileSystemSettingsTabMessage(_)`
    // appearing at all already identifies this exact message path.
    let is_cache_delete_requested = |messages: &[Message]| {
        messages.iter().any(|message| {
            matches!(
                message,
                Message::SettingsDialogMessage(
                    settings_dialog::message::Message::FileSystemSettingsTabMessage(_)
                )
            )
        })
    };

    let space_messages = tap_key_while_focused(&app, target.clone(), Key::Named(Named::Space));
    eprintln!("=== Space on focused Cache delete -> {space_messages:?} ===");
    assert!(
        is_cache_delete_requested(&space_messages),
        "Space on a focused design::control must publish CacheDeleteRequested here, or \
         Space itself is broken in this harness and the Enter finding below would not be \
         isolated from that"
    );

    let enter_messages = tap_key_while_focused(&app, target, Key::Named(Named::Enter));
    eprintln!("=== Enter on focused Cache delete -> {enter_messages:?} ===");

    // Review 198, item 1's headless half: does arama's own tree publish
    // Enter the same way it publishes Space, for a focused
    // snora::design::control, independent of any real GUI session or
    // harness? If this assertion passes, snora's control is doing what
    // review 198 read from its source (Enter handled like Space) and
    // arama is not swallowing it anywhere upstream of that - the real-
    // window finding of "Return does nothing" then points at the
    // harness (wtype/the Return mapping), not at arama's own code.
    assert!(
        is_cache_delete_requested(&enter_messages),
        "Enter on a focused design::control produced no CacheDeleteRequested (got \
         {enter_messages:?}, Space on the same target produced {space_messages:?}) - \
         arama's own widget tree does not publish Enter the same way it publishes Space \
         here, independent of any real GUI session"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
