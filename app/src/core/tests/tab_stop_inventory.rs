//! T086 §6.6: the committed regression guard for RFC 054's keyboard
//! reach. Every screen and overlay this task covers must have at least
//! one Tab stop; a plain `button`/`checkbox`/`slider`/`pick_list` added
//! later, which iced cannot focus, shows up here as a screen with zero
//! stops. Adapted from T085 F1's own probe (review 192's
//! `tab_order_probe.rs`), which first proved this technique against the
//! real `App::view()` - that probe used `iced_test`'s *public*
//! re-exports of `iced_core`/`iced_runtime` to call the one operation
//! (`Operation::focusable`) `Simulator` itself relies on but does not
//! expose a way to invoke directly.

use super::*;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome};
use iced_test::core::{Font, Rectangle, Size};
use iced_test::runtime::{UserInterface, user_interface};

type Renderer = iced_test::renderer::Renderer;

/// Mirrors `Simulator::with_size`'s own construction
/// (`iced_test-0.14.0/src/simulator.rs:60-93`), including its font
/// loading - `App::settings()` names one (`LUCIDE_FONT_BYTES`), needed
/// for any screen with an icon-only control.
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

/// One focus target, in the order `Operation::focusable` visits it -
/// the same order Tab moves through (snora's `sequential_focus` is a
/// plain traversal with no reordering after).
#[derive(Debug, Clone)]
struct Stop {
    id: Option<Id>,
    #[allow(dead_code)]
    bounds: Rectangle,
}

struct Inventory {
    stops: Vec<Stop>,
}

impl<T> Operation<T> for Inventory {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn Focusable) {
        self.stops.push(Stop {
            id: id.cloned(),
            bounds,
        });
    }

    fn finish(&self) -> Outcome<T> {
        Outcome::None
    }
}

/// Every focus target in Tab order, for whatever `app.view()` renders
/// right now, at the GUI default window size.
fn tab_order(app: &App) -> Vec<Stop> {
    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);

    // One redraw pass first - layout must run before `operate()` sees
    // real bounds (an un-drawn tree reports the zero rectangle for
    // anything measured during draw, e.g. a wrapped text row).
    let _ = raw.update(
        &[iced_test::core::Event::Window(
            iced_test::core::window::Event::RedrawRequested(iced_test::core::time::Instant::now()),
        )],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );

    let mut op = Inventory { stops: Vec::new() };
    raw.operate(&renderer, &mut operation::black_box::<Message, _>(&mut op));
    op.stops
}

fn with_app(state_name: &'static str, build_app: impl FnOnce(&mut App)) -> Vec<Stop> {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home(&format!("t086-tab-stops-{state_name}"));
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    build_app(&mut app);
    let stops = tab_order(&app);

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    stops
}

/// T086 R2 (review 196): `!stops.is_empty()` alone would still pass if a
/// later change added one stray non-stop `button` to a screen that
/// already had stops - it would never catch the regression this test
/// exists for. Every call site below instead asserts the *exact* count
/// F1 (review 192) measured or this task changed it to, so a single
/// added/removed stop fails here immediately.
fn assert_exact_stop_count(state_name: &str, stops: &[Stop], expected: usize) {
    assert_eq!(
        stops.len(),
        expected,
        "{state_name} must have exactly {expected} Tab stop(s), found {} - a stray \
         button/checkbox/slider/pick_list was added or removed",
        stops.len()
    );
}

/// The side rail (T064/T085) is reachable at the start of Tab order on
/// every *page* this task covers (not a dialog - snora's modal
/// containment removes the rest of the tree from `operate()` while one
/// is open, confirmed by `confirm_dialog_opens_with_a_stop_at_cancel`,
/// `media_focus_dialog_has_stops` and `similar_pairs_dialog_has_stops`
/// below each having far fewer stops than rail + their own content
/// would need). The rail's three items have no custom id of their own
/// (`snora-widgets-0.65.0/src/sidebar.rs` never calls `.id(...)`), so
/// what is assertable is that iced did register each as a *stop at
/// all* (`Some`, even if an anonymous auto-assigned one) - not a
/// specific value, which would be a global, run-order-dependent
/// counter and not a stable identity to assert against.
fn assert_rail_is_first_three_stops(state_name: &str, stops: &[Stop]) {
    assert!(
        stops.len() >= 3 && stops[0..3].iter().all(|s| s.id.is_some()),
        "{state_name}: the side rail's three items (Explorer, Cache, Settings) must be \
         the first three Tab stops, each with an id"
    );
}

#[test]
fn setup_wizard_has_stops() {
    let stops = with_app("setup", |_app| {});
    // No rail yet (shown only once setup finishes) and no custom id on
    // this screen - count is the whole guard.
    assert_exact_stop_count("the setup wizard", &stops, 4);
}

#[test]
fn explorer_aside_closed_has_stops() {
    let stops = with_app("explorer-closed", |app| {
        app.setup.finished = true;
        // Similar pairs is disabled (hence not a stop at all - snora's
        // rule) unless explicitly enabled; enabled here so this
        // screen's own instance of R2's required "Similar pairs" id
        // check has a scenario to run against.
        app.header.set_similar_pairs_available(true);
    });
    assert_exact_stop_count("the explorer (aside closed)", &stops, 9);
    assert_rail_is_first_three_stops("the explorer (aside closed)", &stops);
    assert!(
        stops.iter().any(|s| s.id.as_ref()
            == Some(&Id::from(
                arama_ui_layout::header::Header::SIMILAR_PAIRS_BUTTON_ID
            ))),
        "the explorer (aside closed), with Similar pairs enabled, must have a stop at \
         the Similar pairs button"
    );
}

#[test]
fn explorer_aside_open_has_stops() {
    let stops = with_app("explorer-open", |app| {
        app.setup.finished = true;
        app.aside_open = true;
    });
    // T087 (handoff §6.5): was 8 before this task - the folder tree had
    // no Tab stop of its own at all. Now wrapped in one
    // `snora::design::control` (`aside::TREE_CONTROL_ID`), so opening
    // the aside adds exactly one stop, regardless of how many rows the
    // tree currently shows (RFC 048) - 9.
    assert_exact_stop_count("the explorer (aside open)", &stops, 9);
    assert_rail_is_first_three_stops("the explorer (aside open)", &stops);
    assert!(
        stops
            .iter()
            .any(|s| s.id.as_ref() == Some(&Id::from(arama_ui_layout::aside::TREE_CONTROL_ID))),
        "the explorer (aside open) must have a stop at the folder tree's own wrapper \
         control (TREE_CONTROL_ID)"
    );
}

/// T087 (handoff §6.2, §7): the gallery is empty in every other
/// Explorer fixture above (nothing populates `dir_path_thumbnail_path_map`
/// in `with_app`'s closures), so `explorer_aside_closed_has_stops`'s
/// count of 9 never exercises the one new stop this task adds
/// (`Gallery::CURRENT_ITEM_ID`, wrapping whichever item is current - §10:
/// never one stop per thumbnail).
///
/// T087 rework (review 202 R4): a single file cannot tell "one stop for
/// the whole gallery" apart from "one stop per item" - both give the
/// same count (10) with only one item to count. Thirty files across
/// two folders would catch a regression to one control per thumbnail
/// (31 stops instead of 10) that a one-file fixture cannot.
#[test]
fn explorer_gallery_populated_has_a_stop_at_the_current_item() {
    let stops = with_app("explorer-gallery-populated", |app| {
        app.setup.finished = true;
        // Same baseline as `explorer_aside_closed_has_stops` (9, with
        // Similar pairs enabled) - this test adds only the one new
        // thing it is about (a populated gallery), not a second,
        // unrelated baseline to keep track of.
        app.header.set_similar_pairs_available(true);
        let _ = app.gallery.set_dir_path_thumbnail_path_map(
            thirty_files_across_two_folders(),
            100,
            1.0,
        );
    });
    // One more than the empty-gallery fixture's 9 (`explorer_aside_
    // closed_has_stops`): the current item's own wrapper control - the
    // count 30 real files would land on if the gallery ever regressed
    // to one control per thumbnail is called out explicitly in the
    // assertion message below, so a future failure here says what it
    // means rather than just "10 != 31".
    assert_exact_stop_count("the explorer with a populated gallery", &stops, 10);
    assert_rail_is_first_three_stops("the explorer with a populated gallery", &stops);
    assert!(
        stops.iter().any(|s| s.id.as_ref()
            == Some(&Id::from(
                arama_ui_main::views::gallery::Gallery::CURRENT_ITEM_ID
            ))),
        "a populated gallery must have a stop at the current item's own wrapper control \
         (CURRENT_ITEM_ID), with exactly 30 files across two folders present - 10 stops \
         total, not 31 (one per thumbnail, handoff §10's own prohibited shortcut)"
    );
}

/// T087 rework (review 202 R4): thirty files across two folders -
/// shared by `explorer_gallery_populated_has_a_stop_at_the_current_item`
/// above and `layout_matrix.rs`'s own `gallery_populated` state, so
/// R1's per-folder-row layout is exercised wherever a populated gallery
/// fixture is needed, not just in the gallery crate's own tests.
pub(crate) fn thirty_files_across_two_folders()
-> std::collections::BTreeMap<std::path::PathBuf, std::collections::BTreeMap<String, String>> {
    let mut map = std::collections::BTreeMap::new();

    let mut folder_a = std::collections::BTreeMap::new();
    for i in 0..17 {
        folder_a.insert(format!("a{i:02}.jpg"), format!("a{i:02}-thumb.jpg"));
    }
    map.insert(missing_test_path().join("a"), folder_a);

    let mut folder_b = std::collections::BTreeMap::new();
    for i in 0..13 {
        folder_b.insert(format!("b{i:02}.jpg"), format!("b{i:02}-thumb.jpg"));
    }
    map.insert(missing_test_path().join("b"), folder_b);

    map
}

#[test]
fn cache_page_has_stops() {
    let stops = with_app("cache", |app| {
        app.setup.finished = true;
        app.nav_page = NavPage::Cache;
    });
    // Fixed fixture (review 196's own requirement for a data-dependent
    // count): `self.rows` is empty by construction here (nothing ever
    // populates it in this test), so the count below is not sensitive
    // to how many directories happen to be cached - add-form (2) +
    // prune-row (2) + filter-row (2) + rail (3), no per-row controls.
    assert_exact_stop_count("the cache page", &stops, 9);
    assert_rail_is_first_three_stops("the cache page", &stops);
}

#[test]
fn settings_general_tab_has_stops() {
    let stops = with_app("settings-general", |app| {
        app.setup.finished = true;
        app.nav_page = NavPage::Settings;
    });
    assert_exact_stop_count("Settings (General tab)", &stops, 15);
    // The side rail's Settings item is itself a stop (T064), with a
    // stable id (T085). At least one stop on this screen must carry it,
    // or Shift+F6/Tab back to the rail from here would land nowhere.
    assert_rail_is_first_three_stops("Settings (General tab)", &stops);
}

#[test]
fn settings_ai_tab_has_stops() {
    // T086 (handoff §4, F1's finding): `Tab` is now `pub use`-exported
    // from `arama-ui-widgets`, so this tab can finally be selected from
    // outside that crate - F1 could not drive this test at all.
    use arama_ui_widgets::dialog::settings_dialog;

    let stops = with_app("settings-ai", |app| {
        app.setup.finished = true;
        app.nav_page = NavPage::Settings;
        let _ = app
            .settings_page
            .update(settings_dialog::message::Message::TabSelect(
                settings_dialog::Tab::Ai,
            ));
    });
    assert_exact_stop_count("Settings (AI tab)", &stops, 12);
    assert_rail_is_first_three_stops("Settings (AI tab)", &stops);
}

#[test]
fn settings_file_system_tab_has_stops() {
    use arama_ui_widgets::dialog::settings_dialog;

    let stops = with_app("settings-fs", |app| {
        app.setup.finished = true;
        app.nav_page = NavPage::Settings;
        let _ = app
            .settings_page
            .update(settings_dialog::message::Message::TabSelect(
                settings_dialog::Tab::FileSystem,
            ));
    });
    assert_exact_stop_count("Settings (File system tab)", &stops, 9);
    assert_rail_is_first_three_stops("Settings (File system tab)", &stops);
    assert_eq!(
        stops[7].id,
        Some(Id::from(
            arama_ui_widgets::dialog::settings_dialog::FileSystemSettings::CACHE_DELETE_BUTTON_ID
        )),
        "Settings (File system tab): the 8th Tab stop (0-indexed 7, after the rail \
         and this tab's own informational rows) must be Cache delete"
    );
}

#[test]
fn settings_about_tab_has_stops() {
    use arama_ui_widgets::dialog::settings_dialog;

    let stops = with_app("settings-about", |app| {
        app.setup.finished = true;
        app.nav_page = NavPage::Settings;
        let _ = app
            .settings_page
            .update(settings_dialog::message::Message::TabSelect(
                settings_dialog::Tab::About,
            ));
    });
    // The About tab's repository link is now `snora::design::button::link`
    // (T086 §6.4), a control, so it must be a stop like every other one.
    assert_exact_stop_count("Settings (About tab)", &stops, 9);
    assert_rail_is_first_three_stops("Settings (About tab)", &stops);
}

#[test]
fn confirm_dialog_opens_with_a_stop_at_cancel() {
    use arama_ui_widgets::dialog::confirm_dialog::ConfirmDialog;

    let stops = with_app("confirm", |app| {
        app.setup.finished = true;
        app.dialog = Some(Dialog::Confirm(ConfirmDialog::new(
            arama_i18n::t("confirm.cache_delete.title"),
            arama_i18n::t("confirm.cache_delete.body"),
            arama_i18n::t("confirm.cache_delete.confirm"),
        )));
    });
    assert_exact_stop_count("the Confirm dialog", &stops, 2);
    assert_eq!(
        stops[0].id,
        Some(Id::from(ConfirmDialog::CANCEL_BUTTON_ID)),
        "the Confirm dialog's first Tab stop must be its own Cancel button, \
         where §6.5 sends initial focus"
    );
}

#[test]
fn media_focus_dialog_has_stops() {
    use arama_env::cache_lookup_strategy::CacheLookupStrategy;
    use arama_ui_widgets::dialog::media_focus_dialog::MediaFocusDialog;

    let stops = with_app("media-focus", |app| {
        app.setup.finished = true;
        app.dialog = Some(Dialog::MediaFocusDialog(MediaFocusDialog::new(
            missing_test_path(),
            CacheLookupStrategy::default(),
            0.0,
            None,
            1.0,
        )));
    });
    assert_exact_stop_count("the media focus dialog", &stops, 4);
    assert_eq!(
        stops[3].id,
        Some(Id::from(MediaFocusDialog::CLOSE_BUTTON_ID)),
        "the media focus dialog's last Tab stop must be its own Close button, \
         where §6.5 sends initial focus"
    );
}

#[test]
fn similar_pairs_dialog_has_stops() {
    use arama_ui_widgets::dialog::similar_pairs_dialog::SimilarPairsDialog;
    use swdir::DirNode;

    let stops = with_app("similar-pairs", |app| {
        app.setup.finished = true;
        let dir_node = DirNode {
            path: missing_test_path(),
            sub_dirs: vec![],
            files: vec![],
        };
        app.dialog = Some(Dialog::SimilarPairsDialog(SimilarPairsDialog::new(
            dir_node,
            Some(vec![]),
            0.0,
            None,
            1.0,
        )));
    });
    // This dialog had no Close control at all until this task added
    // one (discrepancy, disclosed: §4's change-scope list does not name
    // `similar_pairs_dialog`'s files, but §6.5's own table names "Close"
    // as its focus-on-open target, and this test's first run proved the
    // dialog had genuinely zero Tab stops without it - snora's modal
    // containment removes the rest of the tree from `operate()` while a
    // dialog is open, so there was nothing left to focus at all).
    // Treated §6.5 as authoritative over §4's omission, the same call
    // T089 made for `header.rs` (review 191).
    assert_exact_stop_count("the similar pairs dialog", &stops, 1);
    assert_eq!(
        stops[0].id,
        Some(Id::from(SimilarPairsDialog::CLOSE_BUTTON_ID)),
        "the similar pairs dialog's only Tab stop must be its own Close button, \
         where §6.5 sends initial focus"
    );
}

/// T104 (handoff §6.2, §7): the searching state (`pairs == None`, before
/// `EmbeddingsReady` arrives) must have a Close stop too, with the same
/// id as the result state above - not a second, forgotten footer with
/// no Tab stop at all, which is what T103's capture found.
#[test]
fn similar_pairs_dialog_has_a_stop_at_close_while_searching() {
    use arama_ui_widgets::dialog::similar_pairs_dialog::SimilarPairsDialog;
    use swdir::DirNode;

    let stops = with_app("similar-pairs-searching", |app| {
        app.setup.finished = true;
        let dir_node = DirNode {
            path: missing_test_path(),
            sub_dirs: vec![],
            files: vec![],
        };
        app.dialog = Some(Dialog::SimilarPairsDialog(SimilarPairsDialog::new(
            dir_node, None, 0.0, None, 1.0,
        )));
    });
    assert_exact_stop_count("the similar pairs dialog while searching", &stops, 1);
    assert_eq!(
        stops[0].id,
        Some(Id::from(SimilarPairsDialog::CLOSE_BUTTON_ID)),
        "the similar pairs dialog's only Tab stop while searching must be its own Close \
         button, the same id as once a result arrives"
    );
}
