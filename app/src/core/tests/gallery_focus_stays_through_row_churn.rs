//! Handoff T102 §6.4 (snora 0.74, RFC-149: "focus follows the reader's
//! control across row churn if the control has a stable id"). Proven
//! here against arama's own real `Gallery`, the same way
//! `gallery_current_item_scroll.rs` proves 0.69's `into_view` directly
//! rather than inferring either claim from the migration guide alone
//! (handoff §10's own prohibition).
//!
//! The data-level half of this - `Gallery::reconcile_current` keeps the
//! current item's own key if it still exists after the map changes
//! (`crates/ui/main/src/core/views/gallery.rs`) - already existed
//! before this task and is not new; what 0.74 adds is the *widget*
//! half: `CURRENT_ITEM_ID` is always one stable id (never a position-
//! or `Id::unique()`-derived one, handoff §10's own prohibition), so
//! snora's own focus-continuity mechanism can keep the real widget
//! `Tree`'s focus on it even though the *row* it renders in shifts.
//! That widget-level claim needs the same cross-frame technique
//! `focus_continuity_after_activation.rs`'s own doc comment names and
//! guards against getting wrong: building the second frame's
//! `UserInterface` from the *first* frame's `into_cache()`, never a
//! fresh `Cache::default()` - a fresh cache would throw away every
//! widget's retained state, including focus, and "prove" row churn
//! breaks focus regardless of what snora or arama actually do.

use super::*;
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome, focusable};
use iced_test::core::{Font, Size};
use iced_test::runtime::{UserInterface, user_interface};

use arama_ui_main::views::gallery::Gallery;

type Renderer = iced_test::renderer::Renderer;

/// Mirrors `gallery_current_item_scroll::build` exactly.
fn build<'a>(
    element: impl Into<iced::Element<'a, Message, iced::Theme, Renderer>>,
    size: Size,
    cache: user_interface::Cache,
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

    let raw = UserInterface::build(element, size, cache, &mut renderer);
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

/// One real, decodable thumbnail - the same file every other gallery
/// test in this codebase uses, and for the same reason
/// (`gallery_current_item_scroll.rs`'s own comment: a path that does
/// not exist is cached as a failed load and panics the next time the
/// same image is measured, and this test lays the gallery out more
/// than once).
fn thumbnail() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../packaging/icons/hicolor/32x32/io.github.nabbisen.arama.png"
    )
    .to_owned()
}

/// One folder, with exactly the five keys named in `keys` - each
/// mapped to the same real thumbnail file.
fn one_folder_with_keys(
    dir: std::path::PathBuf,
    keys: &[&str],
) -> std::collections::BTreeMap<std::path::PathBuf, std::collections::BTreeMap<String, String>> {
    let mut inner = std::collections::BTreeMap::new();
    for key in keys {
        inner.insert((*key).to_owned(), thumbnail());
    }
    let mut outer = std::collections::BTreeMap::new();
    outer.insert(dir, inner);
    outer
}

/// Read-only: is `CURRENT_ITEM_ID` focused right now, in this tree?
struct CurrentItemFocusProbe {
    found_at_all: bool,
    focused: bool,
}

impl Operation<()> for CurrentItemFocusProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if id.is_some_and(|id| *id == Id::from(Gallery::CURRENT_ITEM_ID)) {
            self.found_at_all = true;
            self.focused = state.is_focused();
        }
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn current_item_is_focused(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> bool {
    let mut probe = CurrentItemFocusProbe {
        found_at_all: false,
        focused: false,
    };
    raw.operate(renderer, &mut probe);
    assert!(
        probe.found_at_all,
        "CURRENT_ITEM_ID must be in the tree, focused or not - the gallery must not be empty"
    );
    probe.focused
}

#[test]
fn focus_stays_on_the_current_item_after_files_are_added_before_it_in_render_order() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("gallery-focus-stays-through-row-churn");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let dir = missing_test_path().join("gallery-row-churn");

    let mut app = App::new().0;
    app.setup.finished = true;
    // Starts with one file only, "f05" - the sole, and so the current,
    // entry. `visible_entries`/`reconcile_current`
    // (`crates/ui/main/src/core/views/gallery.rs`) pick the first (and
    // only) entry as current the moment the map is set.
    let _ = app.gallery.set_dir_path_thumbnail_path_map(
        one_folder_with_keys(dir.clone(), &["f05"]),
        100,
        1.0,
    );
    let current_before = app.gallery.current_item_path();
    assert!(
        current_before.is_some(),
        "the gallery must have a current item once its map holds one file"
    );

    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size, user_interface::Cache::default());
    redraw(&mut renderer, &mut raw);

    assert!(
        !current_item_is_focused(&renderer, &mut raw),
        "nothing is focused yet - this test's own baseline"
    );

    // The same technique `gallery_current_item_scroll.rs` already uses:
    // `app.update`'s own returned `Task` (`focus(Gallery::
    // CURRENT_ITEM_ID)`, fired by whatever production path moved
    // `current` here) cannot be run by this raw harness, so the
    // `Operation` it carries is applied directly - this is what moves
    // focus onto the current item "without the pointer".
    let mut focus_op = focusable::focus::<()>(Id::from(Gallery::CURRENT_ITEM_ID));
    raw.operate(&renderer, &mut focus_op);
    redraw(&mut renderer, &mut raw);
    assert!(
        current_item_is_focused(&renderer, &mut raw),
        "focusing CURRENT_ITEM_ID by its own id must actually focus it - this test's own \
         setup, before row churn even happens"
    );

    // Carry the *first* frame's `Tree` state (focus included) into the
    // second - never a fresh `Cache::default()`, which would throw
    // that state away and "prove" row churn breaks focus regardless of
    // what snora or arama actually do
    // (`focus_continuity_after_activation.rs`'s own doc comment on
    // `tap_enter_at`/`focus_index_after_next_frame` names exactly this
    // mistake).
    let cache = raw.into_cache();

    // Four files added, each sorting *before* "f05" in the same
    // folder's own `BTreeMap` - "f05" is still present, so
    // `reconcile_current` (unchanged production code) keeps it as
    // `current`, but `visible_entries`' flat, map-order sequence now
    // draws it fifth instead of first: real row churn, not merely a
    // same-position rebuild.
    let _ = app.gallery.set_dir_path_thumbnail_path_map(
        one_folder_with_keys(dir, &["f01", "f02", "f03", "f04", "f05"]),
        100,
        1.0,
    );
    let current_after = app.gallery.current_item_path();
    assert_eq!(
        current_after, current_before,
        "Gallery::reconcile_current (unchanged production code, not new to this task) must \
         keep the same current key once files that sort before it are added - current_before \
         ={current_before:?}, current_after={current_after:?}"
    );

    let element = app.view();
    let mut raw = UserInterface::build(element, size, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let focused_after_churn = current_item_is_focused(&renderer, &mut raw);
    eprintln!(
        "=== T102 §6.4: CURRENT_ITEM_ID focused after adding 4 files before it = \
         {focused_after_churn}, current key unchanged = {} ===",
        current_after == current_before
    );
    assert!(
        focused_after_churn,
        "snora 0.74's own focus-continuity (RFC-149: 'focus follows the reader's control \
         across row churn if the control has a stable id') must keep CURRENT_ITEM_ID focused \
         after files that sort before it are added and the frame is rebuilt from the carried \
         cache - the id is unchanged (CURRENT_ITEM_ID is a fixed constant, never derived from \
         row position), only the row it is drawn in moved"
    );
    assert_eq!(
        current_after, current_before,
        "the current key itself must still be unchanged after the redraw too, restated for \
         clarity"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
