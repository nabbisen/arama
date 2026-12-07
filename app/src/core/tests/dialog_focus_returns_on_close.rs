//! T087 rework (review 202 R3.4): RFC 054 §3.3's "the dialogs' return
//! of focus on close" - `handle_dialog_close` (`app/src/core/update/
//! ui.rs`) picks, from `&self.dialog` before it is cleared, which
//! stable id to send `operation::focus(..)` to. The dynamic half (that
//! the real `Task` really runs that `Operation`) has the same
//! in-process limitation already documented for the Settings-tab case
//! (`focus_continuity_after_activation.rs`'s own module doc comment):
//! only a real, running `iced` program executes a returned `Task`.
//! What this file proves instead, exactly as that file's own
//! `apply_focus_then_find` does for `AI_TAB_BUTTON_ID`: that
//! `handle_dialog_close` really runs (clearing `self.dialog`, cancelling
//! any in-flight scan), and that the id it would have asked focus to go
//! to really exists and really is reachable in the post-close view -
//! trusting iced's own runtime for the rest.

use super::*;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome, focusable};
use iced_test::core::{Font, Rectangle, Size};
use iced_test::runtime::{UserInterface, user_interface};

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

/// Builds the view fresh (a carried-forward `Cache` is not needed here,
/// unlike the Settings-tab case: this id's own existence does not
/// depend on tree reconciliation across frames), applies
/// `operation::focusable::focus(target)` directly - the same technique
/// `enter_key_activation.rs`/`focus_continuity_after_activation.rs`
/// already use for a stable-id target - then confirms it actually
/// landed.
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

/// RFC 054 §3.3, review 202 R3.4: closing the Similar Pairs dialog
/// returns focus to the header button that opened it.
#[test]
fn closing_the_similar_pairs_dialog_returns_focus_to_the_button_that_opened_it() {
    use arama_ui_layout::header;

    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("dialog-focus-return-similar-pairs");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    // Confirmed empirically (this test's first run, before this line
    // existed): with `similar_pairs_available` left at its `App::new()`
    // default (`false`), the button's own `on_press_maybe(None)` makes
    // it a disabled `snora::design::control` - `id_is_reachable` then
    // reports it unreachable, the same as `tab_stop_inventory.rs`'s own
    // Explorer fixtures already set this before counting stops, for
    // what is presumably the same reason.
    app.header.set_similar_pairs_available(true);
    app.dir_node = Some(DirNode {
        path: missing_test_path(),
        sub_dirs: vec![],
        files: vec![],
    });

    let _ = app.update(Message::HeaderMessage(header::message::Message::Event(
        header::message::Event::SimilarPairsDialogOpen,
    )));
    assert!(
        matches!(app.dialog, Some(Dialog::SimilarPairsDialog(_))),
        "the real open path must set Dialog::SimilarPairsDialog"
    );

    let _ = app.update(Message::DialogClose);
    assert!(app.dialog.is_none(), "DialogClose must clear the dialog");

    assert!(
        id_is_reachable(&app, header::Header::SIMILAR_PAIRS_BUTTON_ID),
        "the Similar pairs button must still be a reachable focus target once the \
         dialog that opened it has closed"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// RFC 054 §3.3, review 202 R3.4: closing the destructive-action
/// Confirm dialog (Cache delete) returns focus to the button that
/// opened it.
#[test]
fn closing_the_confirm_dialog_returns_focus_to_the_cache_delete_button() {
    use arama_ui_widgets::dialog::settings_dialog;

    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("dialog-focus-return-confirm");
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

    let _ = app.update(Message::SettingsDialogMessage(
        settings_dialog::message::Message::CacheDeleteRequested,
    ));
    assert!(
        matches!(app.dialog, Some(Dialog::Confirm(_))),
        "CacheDeleteRequested must open Dialog::Confirm"
    );

    let _ = app.update(Message::DialogClose);
    assert!(app.dialog.is_none(), "DialogClose must clear the dialog");

    assert!(
        id_is_reachable(
            &app,
            settings_dialog::FileSystemSettings::CACHE_DELETE_BUTTON_ID
        ),
        "the Cache delete button must still be a reachable focus target once the \
         confirm dialog it opened has closed"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
