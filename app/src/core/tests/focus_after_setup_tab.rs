//! Review 198 (T093 rework, H1), part 2: the real-window walk named
//! Setup's first two Tabs (Download, Skip - review 198's follow-up,
//! "Accepted") but left the third open ("a real pixel diff with no
//! control visibly ringed"). This answers it headlessly: press Tab
//! three times on the clean mapping (ffmpeg present, models missing)
//! T086's walk used, and name the widget after each.
//!
//! **Review 198's own premise does not hold for this fixture**: it
//! says "the inventory says Setup has 4 stops total - use that to help
//! identify which widget the third Tab should be", but
//! `tab_stop_inventory.rs`'s `setup_wizard_has_stops` counts 4 only for
//! its own *unqualified* fixture (plain `App::new()`, nothing else) -
//! and that fixture's ffmpeg state is `Downloader::new`'s own
//! construction-time placeholder (`ExternalRequired`,
//! `crates/ui/main/src/core/components/setup/downloader.rs:85-96`),
//! never resolved against the real system because nothing drives its
//! async check to completion there. The "ffmpeg present" fixture this
//! file actually builds (via `Setup::set_ffmpeg_ready(true)`, see
//! below) has only **2** Tab stops - confirmed below, not assumed -
//! so there is no third stop to name at all; Tab 3 leaves the group
//! entirely instead. Flagged rather than silently reconciled.
//!
//! Same bypass as `focus_after_f6_cycle.rs` (see that file's own doc
//! comment for the full reasoning): `snora::keyboard::traverse` (Tab's
//! handler, `snora-0.65.0/src/keyboard.rs:239-255`) wraps exactly one
//! call to `snora_interaction::sequential_focus` in an opaque `Task`,
//! so this calls `sequential_focus` itself against a real
//! `UserInterface` built from `App::view()`, the same real, pinned
//! (`=0.65.0`) function `traverse` calls - not a re-derivation of it.

use super::*;
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Font, Size};
use iced_test::runtime::{UserInterface, user_interface};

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

/// Read-only: which focus target `is_focused()` right now, by its
/// position in traversal order (the same order Tab visits - comparable
/// with `tab_stop_inventory.rs`'s own counts) and its `Id` if it
/// carries one. No region tracking here - Setup has no side rail or
/// AppLayout skeleton yet (`App::view()` returns early for it), so F6's
/// zone concept does not apply; see `focus_after_f6_cycle.rs` for that.
/// Also counts every stop seen, win or not - `total` is read once, in
/// `finish`, to cross-check `tab_stop_inventory.rs`'s own count against
/// this exact fixture rather than trusting it blindly (see this file's
/// own doc comment: `Downloader::new`, `crates/ui/main/src/core/
/// components/setup/downloader.rs:85-96`, starts ffmpeg in
/// `ExternalRequired` unconditionally - a placeholder, not a real
/// check - until something calls `Setup::set_ffmpeg_ready`, so the
/// *unqualified* fixture `tab_stop_inventory.rs` uses and the *named*
/// "ffmpeg present" fixture review 198 asks for are not obviously the
/// same stop count, and this test does not assume they are).
struct FocusProbe {
    index: usize,
    found: Option<(usize, Option<Id>)>,
    total: usize,
}

impl FocusProbe {
    fn new() -> Self {
        Self {
            index: 0,
            found: None,
            total: 0,
        }
    }
}

impl Operation<()> for FocusProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.found = Some((self.index, id.cloned()));
        }
        self.index += 1;
        self.total += 1;
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn current_focus(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> (Option<(usize, Option<Id>)>, usize) {
    let mut probe = FocusProbe::new();
    raw.operate(renderer, &mut probe);
    (probe.found, probe.total)
}

/// `sequential_focus` is built the same two-pass way `zone_focus` is
/// (`operation::then`, `snora-interaction-0.65.0/src/sequence.rs:138-155`)
/// - see `focus_after_f6_cycle.rs`'s own `drive_to_completion` doc
/// comment for why a single `raw.operate` call only runs the first
/// ("Look") pass and never actually moves focus; this drives the
/// `Outcome::Chain` it returns through to completion the same way.
fn drive_to_completion(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
    mut op: impl Operation<()> + 'static,
) {
    raw.operate(renderer, &mut op);
    if let Outcome::Chain(mut next) = op.finish() {
        loop {
            raw.operate(renderer, &mut next);
            match next.finish() {
                Outcome::Chain(deeper) => next = deeper,
                _ => break,
            }
        }
    }
}

#[test]
fn setup_third_tab_on_a_clean_mapping() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("focus-after-setup-tab");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    // A fresh scratch `ARAMA_DATA_HOME` has no cached AI models ("models
    // missing") with no override needed. ffmpeg is different: `App::new()`
    // alone never drives the real, asynchronous ffmpeg-presence check to
    // completion (`app/src/core.rs`'s `ffmpeg_task` is only *returned*, not
    // run - there is no executor here), so without this call `Downloader::
    // new`'s own construction-time placeholder
    // (`DownloaderConfig::Ffmepg => DownloadState::ExternalRequired`,
    // `downloader.rs:85-96`) is still in effect - "ffmpeg not yet
    // confirmed", not "ffmpeg present". `Setup::set_ffmpeg_ready` (public,
    // `crates/ui/main/src/core/views/setup.rs:114-116`) is the same
    // state change the real app's own ffmpeg-discovery path applies once
    // it resolves - calling it directly reaches the exact fixture review
    // 198 names ("ffmpeg present, models missing") without needing an
    // async executor to get there.
    let mut app = App::new().0;
    app.setup.set_ffmpeg_ready(true);

    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);
    redraw(&mut renderer, &mut raw);

    let (initial_focus, initial_total) = current_focus(&renderer, &mut raw);
    eprintln!(
        "=== Setup (ffmpeg present, models missing), 0 Tabs -> focus {initial_focus:?}, \
         {initial_total} total stop(s) (tab_stop_inventory.rs's unqualified fixture - \
         ffmpeg not yet confirmed - counts 4; this is the same mapping only if ffmpeg's \
         resolved state does not change the count) ==="
    );
    assert!(
        initial_focus.is_none(),
        "a clean Setup screen must start with nothing focused"
    );

    let mut after_each_tab = Vec::new();
    for step in 1..=3 {
        let op = snora_interaction::sequential_focus::<()>(true);
        drive_to_completion(&renderer, &mut raw, op);

        let (found, total) = current_focus(&renderer, &mut raw);
        eprintln!("=== Setup Tab probe, press {step} -> {found:?} ({total} total stop(s)) ===");
        after_each_tab.push((step, found));
    }

    // What the real run found (see this file's own `eprintln!`s above
    // for the actual numbers): with ffmpeg genuinely `set_ffmpeg_ready
    // (true)`, Setup has only **2** Tab stops, not the 4
    // `tab_stop_inventory.rs`'s *unqualified* fixture counts - that
    // fixture's "4" comes from ffmpeg's own construction-time
    // placeholder (`ExternalRequired`, which adds the Recheck/Select
    // buttons `downloader/view.rs`'s `ExternalRequired` branch draws),
    // not from "ffmpeg present". **Review 198's own premise ("Setup
    // has 4 stops total") does not hold for the fixture it names** -
    // it holds only for the different, unqualified fixture
    // `tab_stop_inventory.rs` uses. Reported as found, not forced to
    // match: stop 0 is Download (`setup/view.rs:16-28`), stop 1 is
    // Skip (`setup/view.rs:33-39`), and Tab 3 leaves the group
    // entirely - `snora-0.65.0/src/keyboard.rs`'s own documented rule
    // for `traverse` ("Tab at the end of a group leaves it... nothing
    // is focused until the next Tab, which starts again from the first
    // target") - landing on **nothing**, confirmed directly rather than
    // inferred. This headlessly explains the real-window walk's own
    // finding for Tab 3 ("no control carries a visible ring... a real,
    // non-zero pixel diff was measured (132.6 px)"): the 132.6px was
    // Skip's ring *disappearing*, not landing anywhere else to look for.
    assert_eq!(
        after_each_tab[0].1.as_ref().map(|(index, _)| *index),
        Some(0),
        "Tab 1 on Setup (ffmpeg present, models missing) must land on stop 0 (Download)"
    );
    assert_eq!(
        after_each_tab[1].1.as_ref().map(|(index, _)| *index),
        Some(1),
        "Tab 2 on Setup (ffmpeg present, models missing) must land on stop 1 (Skip)"
    );
    assert_eq!(
        after_each_tab[2].1, None,
        "Tab 3 on Setup (ffmpeg present, models missing - only 2 Tab stops exist) must \
         leave the group entirely, landing on nothing - got {:?}",
        after_each_tab[2].1
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
