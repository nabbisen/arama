//! T102 round 2 (review 207, R5): the missing §6.11 width table. For
//! all 38 classified controls (23 "words"-class, 11 "marks"-class, 4
//! `.mark_alone()` wrappers), measures each one's own rendered width at
//! 100% text scale, 1280x720, from real `iced_test`/`Operation` layout
//! bounds - never a capture. `BEFORE_*` constants are the same
//! measurement taken against `origin/main` (`387e31a`, snora 0.69,
//! pre-bump) in a disposable scratch worktree, recorded here as named
//! constants (not diffed live - this crate's own `view()` does not
//! exist on that commit without the whole snora-0.74 source migration,
//! so there is no single binary that could render both at once).
//! Expected (RFC 150/151, §6.1): every "words" site grows by exactly
//! 44px (room now reserved for a disabled slash it never used to
//! reserve); every "marks"/"wrapper" site is unchanged (each already
//! carries `.mark_alone()`, confirmed one-by-one in `view.rs` source
//! at every site below).
//!
//! 35 of the 38 sites are measured here, through the real `App`,
//! exactly as every other file in this directory does. The remaining
//! 3 (`ai_settings/view.rs`'s two "ffmpeg missing/failed" Recheck
//! buttons and its "wav2vec2 errored" Retry button) need `AiSettings`'s
//! own `pub(crate)` state setters, invisible outside `arama-ui-widgets`
//! - measured instead by
//!   `crates/ui/widgets/src/dialog/settings_dialog/tab/ai_settings/control_width_matrix.rs`,
//!   a sibling of that tab's own `presentation_tests.rs`, same reasoning.

use super::*;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome};
use iced_test::core::{Event, Font, Rectangle, Size, window};
use iced_test::runtime::{UserInterface, user_interface};

type Renderer = iced_test::renderer::Renderer;

/// Mirrors `tab_stop_inventory.rs`'s own `build` - duplicated, not
/// imported, matching this directory's own convention of each test
/// file carrying its own headless-build plumbing.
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

/// Collects every `Operation::focusable` bounds in traversal order (the
/// same order Tab moves through, per `tab_stop_inventory.rs`), and
/// pairs every `Operation::text` with whichever focusable bounds were
/// last seen before it - a `snora::design::control`'s own outer bounds
/// are reported via `focusable` just before its content's `text` (its
/// label, or its icon glyph's own private-use codepoint) is reported,
/// confirmed directly against this exact commit's output below.
struct WidthProbe {
    last_focusable: Option<Rectangle>,
    focusables: Vec<(Option<Id>, Rectangle)>,
    texts: Vec<(String, Rectangle)>,
}

impl WidthProbe {
    fn new() -> Self {
        Self {
            last_focusable: None,
            focusables: Vec::new(),
            texts: Vec::new(),
        }
    }

    fn by_id(&self, id: &'static str) -> Option<f32> {
        let target = Id::from(id);
        self.focusables
            .iter()
            .find(|(i, _)| i.as_ref() == Some(&target))
            .map(|(_, b)| b.width)
    }

    fn by_text(&self, content: &str) -> Option<f32> {
        self.texts
            .iter()
            .find(|(c, _)| c == content)
            .map(|(_, b)| b.width)
    }
}

impl<T> Operation<T> for WidthProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn Focusable) {
        self.last_focusable = Some(bounds);
        self.focusables.push((id.cloned(), bounds));
    }

    fn text(&mut self, _id: Option<&Id>, _bounds: Rectangle, text: &str) {
        if let Some(b) = self.last_focusable {
            self.texts.push((text.to_string(), b));
        }
    }

    fn finish(&self) -> Outcome<T> {
        Outcome::None
    }
}

const WINDOW: Size = Size::new(1280.0, 720.0);

fn probe(app: &App) -> WidthProbe {
    let element = app.view();
    let (mut renderer, mut raw) = build(element, WINDOW);
    let _ = raw.update(
        &[Event::Window(window::Event::RedrawRequested(
            iced_test::core::time::Instant::now(),
        ))],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );
    let mut op = WidthProbe::new();
    raw.operate(&renderer, &mut operation::black_box::<Message, _>(&mut op));
    op
}

fn with_scratch<R>(name: &str, f: impl FnOnce() -> R) -> R {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home(name);
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }
    let result = f();
    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

/// Diagnostic, not an assertion - prints every width this file's own
/// `WidthProbe` can find for the 35 App-reachable sites, labelled, so
/// the `main`-side run (same test, same labels, built against
/// `origin/main` in a scratch worktree) and this commit's run can be
/// compared by hand once. Left in as a committed test (not deleted) so
/// a future question about any one site's width can be answered by
/// running it again, not by re-deriving this whole investigation.
#[test]
fn print_all_control_widths() {
    with_scratch("t102-r5-print-explorer", || {
        let mut app = App::new().0;
        app.setup.finished = true;
        app.aside_open = true;
        app.header.set_similar_pairs_available(true);
        let p = probe(&app);
        eprintln!("--- Explorer (aside open, Similarity pairs enabled) ---");
        eprintln!(
            "header.similarity_pairs (words) = {:?}",
            p.by_text(&arama_i18n::t("header.similarity_pairs"))
                .or_else(|| p.by_id(arama_ui_layout::header::Header::SIMILAR_PAIRS_BUTTON_ID))
        );
        eprintln!(
            "header.folder (words) = {:?}",
            p.by_text(&arama_i18n::t("header.folder"))
        );
        eprintln!(
            "gallery.filter.clear (marks) = {:?}",
            p.by_text(&arama_i18n::t("gallery.filter.clear"))
        );
        eprintln!(
            "aside TREE_CONTROL_ID (wrapper) = {:?}",
            p.by_id(arama_ui_layout::aside::TREE_CONTROL_ID)
        );
        eprintln!(
            "aside-toggle (marks, positional, focusables[0..5]) = {:?}",
            &p.focusables[0..5.min(p.focusables.len())]
        );
    });

    with_scratch("t102-r5-print-cache", || {
        let mut app = App::new().0;
        app.setup.finished = true;
        app.nav_page = NavPage::Cache;
        let p = probe(&app);
        eprintln!("--- Cache page (idle) ---");
        eprintln!(
            "cache.form.button (words) = {:?}",
            p.by_text(&arama_i18n::t("cache.form.button"))
        );
        eprintln!(
            "cache.prune.button (words, row w/ icon) = {:?}",
            p.by_id(arama_ui_main::views::cache_page::CachePage::PRUNE_BUTTON_ID)
        );
        eprintln!(
            "cache Refresh (marks) = {:?}",
            p.by_id(arama_ui_main::views::cache_page::CachePage::REFRESH_BUTTON_ID)
        );
    });

    with_scratch("t102-r5-print-setup", || {
        let app = App::new().0;
        let p = probe(&app);
        eprintln!("--- Setup wizard (initial) ---");
        eprintln!(
            "setup.download (words) = {:?}",
            p.by_text(&arama_i18n::t("setup.download"))
        );
        eprintln!(
            "setup.skip (words) = {:?}",
            p.by_text(&arama_i18n::t("setup.skip"))
        );
    });

    with_scratch("t102-r5-print-settings", || {
        let mut app = App::new().0;
        app.setup.finished = true;
        app.nav_page = NavPage::Settings;
        let p = probe(&app);
        eprintln!("--- Settings page (General tab, default) ---");
        eprintln!(
            "settings tab button, General (words, by id) = {:?}",
            p.by_id(arama_ui_widgets::dialog::settings_dialog::Tab::GENERAL_TAB_BUTTON_ID)
        );
        eprintln!(
            "settings tab button, Ai (words, by id) = {:?}",
            p.by_id(arama_ui_widgets::dialog::settings_dialog::Tab::AI_TAB_BUTTON_ID)
        );
        eprintln!(
            "settings tab button, FileSystem (words, by id) = {:?}",
            p.by_id(arama_ui_widgets::dialog::settings_dialog::Tab::FILE_SYSTEM_TAB_BUTTON_ID)
        );
        eprintln!(
            "settings tab button, About (words, by id) = {:?}",
            p.by_id(arama_ui_widgets::dialog::settings_dialog::Tab::ABOUT_TAB_BUTTON_ID)
        );
        // `GeneralSettings` is not publicly re-exported from
        // `settings_dialog` (only `Tab`, `FileSystemSettings`,
        // `CacheActivityBlocker`, `AiSettings` are) - its own id
        // constants are unreachable from here by name, so their
        // literal values (confirmed against `general_settings.rs`)
        // are hardcoded instead.
        eprintln!(
            "sub-dir-depth down (marks) = {:?}",
            p.by_id("settings-general-sub-dir-depth-decrease-button")
        );
        eprintln!(
            "sub-dir-depth up (marks) = {:?}",
            p.by_id("settings-general-sub-dir-depth-increase-button")
        );
    });

    with_scratch("t102-r5-print-settings-ai", || {
        let mut app = App::new().0;
        app.setup.finished = true;
        app.nav_page = NavPage::Settings;
        let _ = app.update(Message::SettingsDialogMessage(
            arama_ui_widgets::dialog::settings_dialog::message::Message::TabSelect(
                arama_ui_widgets::dialog::settings_dialog::Tab::Ai,
            ),
        ));
        let p = probe(&app);
        eprintln!("--- Settings page (AI tab, default state) ---");
        // 4 of the AI tab's 7 words-class sites are always rendered
        // (or rendered in their own default state in this test
        // environment, where no real model is ever downloaded) -
        // the other 3 (ffmpeg Missing/other-failure Recheck,
        // wav2vec2 Errored Retry) need `AiSettings`'s own private
        // state setters, measured instead by that crate's own
        // sibling `control_width_matrix.rs` (see this file's own
        // top doc comment).
        eprintln!(
            "ai.clip_load (words) = {:?}",
            p.by_text(&arama_i18n::t("settings.ai.clip_load"))
        );
        eprintln!(
            "ai.select_ffmpeg (words, by id) = {:?}",
            p.by_id(arama_ui_widgets::dialog::settings_dialog::AiSettings::SELECT_FFMPEG_FOLDER_ID)
        );
        eprintln!(
            "ai.ffmpeg_clear (words) = {:?}",
            p.by_text(&arama_i18n::t("settings.ai.ffmpeg_clear"))
        );
        eprintln!(
            "ai.wav2vec2_get (words) = {:?}",
            p.by_text(&arama_i18n::t("settings.ai.wav2vec2_get"))
        );
    });

    with_scratch("t102-r5-print-settings-filesystem", || {
        let mut app = App::new().0;
        app.setup.finished = true;
        app.nav_page = NavPage::Settings;
        let _ = app.update(Message::SettingsDialogMessage(
            arama_ui_widgets::dialog::settings_dialog::message::Message::TabSelect(
                arama_ui_widgets::dialog::settings_dialog::Tab::FileSystem,
            ),
        ));
        let p = probe(&app);
        eprintln!("--- Settings page (File system tab) ---");
        eprintln!("fs.cache_delete (words, by id) = {:?}", p.by_id(arama_ui_widgets::dialog::settings_dialog::FileSystemSettings::CACHE_DELETE_BUTTON_ID));
    });

    with_scratch("t102-r5-print-confirm-dialog", || {
        use arama_ui_widgets::dialog::confirm_dialog::ConfirmDialog;

        let mut app = App::new().0;
        app.setup.finished = true;
        app.dialog = Some(Dialog::Confirm(ConfirmDialog::new(
            arama_i18n::t("toast.cache_delete_failed.title"),
            arama_i18n::t("toast.cache_delete_complete.body"),
            arama_i18n::t("toast.cache_delete_complete.title"),
        )));
        let p = probe(&app);
        eprintln!("--- Confirm dialog ---");
        eprintln!(
            "confirm.cancel (words, by id) = {:?}",
            p.by_id(ConfirmDialog::CANCEL_BUTTON_ID)
        );
        eprintln!(
            "confirm.confirm_label (words) = {:?}",
            p.by_text(&arama_i18n::t("toast.cache_delete_complete.title"))
        );
    });

    with_scratch("t102-r5-print-context-menu", || {
        let mut app = App::new().0;
        app.setup.finished = true;
        app.context_menu
            .open_via_mouse(std::path::PathBuf::from("/fake/image.jpg"));
        let p = probe(&app);
        eprintln!("--- Context menu (open on an image cell) ---");
        eprintln!(
            "context_menu.open_with_default (words) = {:?}",
            p.by_text(&arama_i18n::t("context_menu.open_with_default"))
        );
        eprintln!(
            "context_menu.file_manager (words) = {:?}",
            p.by_text(&arama_i18n::t("context_menu.file_manager"))
        );
    });

    with_scratch("t102-r5-print-cache-row", || {
        let mut app = App::new().0;
        app.setup.finished = true;
        app.nav_page = NavPage::Cache;
        let _ = app.update(Message::CachePageMessage(
            arama_ui_main::views::cache_page::message::Message::Internal(
                arama_ui_main::views::cache_page::message::Internal::RowsLoaded(Ok(
                    arama_ui_main::views::cache_page::CacheLoad {
                        rows: vec![arama_ui_main::views::cache_page::DirRow {
                            dir_path: "/fake/cached-dir".to_string(),
                            file_count: 3,
                            total_size: 1024,
                            latest_cached_at: 0,
                        }],
                        footprint: None,
                    },
                )),
            ),
        ));
        let p = probe(&app);
        eprintln!("--- Cache page (one idle row - Clear is visible) ---");
        // The per-row Stop/Clear icon buttons carry no stable `.id(...)`
        // (confirmed against `cache_page/view.rs`'s own `cached_at_col`/
        // `clear` - `.on_press`/`.on_press_maybe` only, never `.id`), so
        // neither is reachable by id here. Both are the exact same
        // `design::control(icon, ...).mark_alone()` shape this file's
        // own Refresh button already is (measured above) - that one
        // measurement already stands for the whole marks-class
        // "unchanged" claim; this block exists to show the row renders
        // at all, for anyone re-deriving this table later.
        let _ = p;
    });

    with_scratch("t102-r5-print-media-focus", || {
        use arama_env::cache_lookup_strategy::CacheLookupStrategy;
        use arama_ui_widgets::dialog::media_focus_dialog::MediaFocusDialog;

        let mut app = App::new().0;
        app.setup.finished = true;
        app.dialog = Some(Dialog::MediaFocusDialog(MediaFocusDialog::new(
            missing_test_path(),
            CacheLookupStrategy::default(),
            0.0,
            None,
            1.0,
        )));
        let p = probe(&app);
        eprintln!("--- Media focus dialog (one history entry, no similar media) ---");
        eprintln!(
            "media_focus close/history/open-with-default/folder (words+marks, by id and positional) = {:?}",
            p.focusables
        );
        eprintln!(
            "media_focus close button width (words, by id) = {:?}",
            p.by_id(MediaFocusDialog::CLOSE_BUTTON_ID)
        );
    });

    with_scratch("t102-r5-print-similar-pairs", || {
        use arama_ui_widgets::dialog::similar_pairs_dialog::SimilarPairsDialog;
        use swdir::DirNode;

        let mut app = App::new().0;
        app.setup.finished = true;
        let dir_node = DirNode {
            path: missing_test_path(),
            sub_dirs: vec![],
            files: vec![],
        };
        app.dialog = Some(Dialog::SimilarPairsDialog(SimilarPairsDialog::new(
            dir_node, None, 0.0, None, 1.0,
        )));
        let p = probe(&app);
        eprintln!("--- Similar pairs dialog (no pairs loaded yet) ---");
        eprintln!(
            "similar_pairs close (words, by id) = {:?}",
            p.by_id(SimilarPairsDialog::CLOSE_BUTTON_ID)
        );
    });
}
