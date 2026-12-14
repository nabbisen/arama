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
//! navigates` **passes with no code change at all** for the rail's
//! Cache transition.
//!
//! **Correction (review 202 round 2, R8): this is not plain `Tree`
//! reconciliation, and it is not reliable.** Tracing into
//! `snora-interaction-0.65.0/src/inert.rs` (prompted by the Settings
//! rail transition failing in the real window - review 202's round 1
//! walk) found the actual mechanism: RFC-120's "after a removal, focus
//! moves to its nearest neighbour", which fires for *any* focused
//! `Control` press (a rail item's Enter included, since it never calls
//! `.removes(..)`) and restores focus only when the whole layer's total
//! focus-target count is unchanged across the press - true for
//! Explorer→Cache by coincidence (both land on 8), false for
//! Explorer→Settings (8 → 15). See `rail_focus_restoration_depends_on_
//! the_whole_layers_total_focus_count_matching` and `focus_after_the_
//! rail_navigates_to_settings_then_one_tab` below for the full account
//! and the source citations - review 198's walk did find a real loss,
//! not a toast, it just didn't reproduce for the one page (Cache) this
//! module happened to test first.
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
//!
//! **T101 (snora 0.69): the expectation below changed because snora
//! fixed the behaviour, not because arama's tree shape changed.** The
//! 0.68 → 0.69 guide §6: *"A tab or side bar item keeps focus after it
//! switches the view … whatever the page gained or lost. Before, if the
//! new view had another number of controls, nothing was focused."* That
//! is RFC-120's count-matching restore, read literally above - 0.69
//! replaces it for exactly this case. `rail_focus_restoration_depends_
//! on_the_whole_layers_total_focus_count_matching` is renamed
//! `focus_stays_on_the_rail_item_after_it_navigates_to_any_page` and no
//! longer branches on whether the before/after counts match - on 0.69
//! both land `found == Some(rail_stop)`. `focus_after_the_rail_
//! navigates_to_settings_then_one_tab` keeps its name (it still
//! describes exactly this scenario) but now asserts focus is kept right
//! after `NavTo(Settings)`, and that one Tab reaches the first Settings
//! tab button (stop 3, General) - not that focus is lost and Tab falls
//! back to stop 0. Both were run unmodified against 0.69 first, to
//! confirm they actually fail with the old (0.65-era) expectations
//! before being rewritten - see the review package's evidence.
//!
//! **Review 203 R3: `focus_stays_on_the_settings_tab_button_after_it_is_
//! selected` rewritten again.** Its first T101 pass kept calling
//! `operation::focusable::focus(AI_TAB_BUTTON_ID)` on the carried-forward
//! frame itself (via `apply_focus_then_find`, described above) and then
//! checking that focus landed there - which only proves the id exists
//! and is reachable by that operation, and would pass even if
//! `.keeps_focus(id)` (this task's own fix, replacing the deleted
//! `operation::focus(tab.button_id())` restore `Task`) did nothing at
//! all, since the test was doing the restoring itself, not observing
//! whether the widget tree did. Rewritten the way the rail tests above
//! actually work: press Enter, apply the resulting messages, build the
//! next frame from the carried cache, and read focus with **nothing
//! applied afterward** - `apply_focus_then_find` is no longer called by
//! anything in this file and is deleted, along with the now-unused
//! `focusable::focus`/`operation::black_box` imports it alone used.
//! Proven to actually test something, not merely to exist: swapping
//! `.keeps_focus(id)` back to `.id(id)` in `settings_dialog/view.rs`
//! made the rewritten test fail (review package evidence), then
//! restoring it made it pass again.

use super::*;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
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

/// T087 rework (review 202 round 2, R8): **the real mechanism behind
/// both the Cache case passing and the Settings case failing**, traced
/// into `snora-interaction-0.65.0/src/inert.rs` rather than guessed at.
///
/// Every page's `Inert` wrapper (`app/src/core/view.rs`'s whole skeleton
/// is one `Inert` layer, built by `snora::render`) implements RFC-120:
/// "after a removal, focus moves to its nearest neighbour". A `Control`
/// press (Enter/Space, or a click) that was **focused when pressed**
/// marks itself (`observe`, `inert.rs:605-620`); at the *next*
/// `RedrawRequested`, `resolve` (`inert.rs:624-674`) surveys the layer's
/// focus targets again and decides where focus goes. Read literally:
///
/// - if the **total count of focus targets in the whole layer** is
///   unchanged (`after.len() == pending.before.len()`), the press
///   "removed nothing" and focus is put back at the same position
///   (`inert.rs:648-650`);
/// - otherwise it tries to find the pressed control's *own* innermost
///   group and match the removed span there (`nearest_in_group`,
///   `inert.rs:354-390`) - but the rail item's group widens outward
///   until it reaches the one group that is not wholly inside the
///   declared "removed" span, which - with no `Group` marker anywhere
///   around the rail (searched: neither `app/src/core/view.rs` nor
///   `snora-widgets-0.65.0/src/sidebar.rs` calls `.group()`/wraps
///   `crate::Group`) - is the **whole layer**: so this still ends up
///   comparing the whole layer's before/after count.
///
/// A rail item never calls `.removes(..)` (confirmed by reading
/// `snora-widgets-0.65.0/src/sidebar.rs`'s `rail_item`/`labelled_rail`),
/// so it declares "removes nothing" - correct for a `Control` that
/// deletes a row in place, but **a nav-rail press does not remove
/// anything; it swaps the entire body for a different page**, which
/// almost never has the same total focus-target count. This test
/// proves the count really is what decides it, not luck: Explorer's
/// body and Cache's land on the **same** total (8, because
/// `CachePage::load_task()`'s synchronous half happens to leave exactly
/// one more row in view than Explorer removes a control elsewhere -
/// not because anything was designed to match), so `resolve` takes the
/// "nothing went" branch and restores focus - **by coincidence**, not
/// because arama's tree shape is sound. Settings has 15 (four tab
/// buttons plus the rest of the dialog), a mismatch `nearest_in_group`
/// cannot resolve, so RFC-120's own, explicitly documented fallback
/// applies: "if the counts do not add up to exactly the declared
/// removal, nothing is focused" (`inert.rs:352-353`).
///
/// **This is snora's own mechanism, operating exactly as it documents
/// itself** (RFC-120, `inert.rs`'s module doc comment) - not arama's
/// tree shape causing iced to rebuild the rail's state (the handoff's
/// hypothesis 1: ruled out, nothing in `app/src/core/view.rs` or
/// `snora-widgets-0.65.0/src/sidebar.rs` makes the rail's own subtree
/// depend on `nav_page` - `SideBar`'s `active` field changes only a
/// style closure, never a widget type), and not "kept but invisible"
/// either (hypothesis 2, literally: `Inert::resolve` really does call
/// the `Unfocus` operation - `inert.rs:663-665` - on every target in
/// the layer before conditionally refocusing one). It is closest to
/// the handoff's third branch ("if it is in snora... stop"): RFC-120's
/// removal-tracking is being applied, correctly per its own documented
/// rule, to an ordinary page navigation that is not a removal at all,
/// and has no way to tell the two apart. Reported here, not worked
/// around - arama has no stable id on a rail item to restore focus to
/// even if it tried (the handoff's own explicit prohibition on a
/// position-based restore in arama's code applies exactly because this
/// is already how position-based restoration is implemented, one layer
/// down, and it is not arama's to patch).
///
/// **T101 (snora 0.69): renamed, and no longer branches on the
/// coincidence.** Run unmodified against 0.69 first (review package
/// evidence) to confirm it still failed with the 0.65-era expectation
/// below (`found == None` for Settings) - it did, because focus is now
/// kept (`Some(2)`) even though the before/after counts still differ
/// (Explorer=8, Settings=15, observed directly). The 0.68 → 0.69 guide
/// §6 - *"A tab or side bar item keeps focus after it switches the view
/// … whatever the page gained or lost. Before, if the new view had
/// another number of controls, nothing was focused."* - is exactly
/// RFC-120's count-matching restore, described above, being replaced.
/// Both cases (Cache's coincidental match and Settings' real mismatch)
/// now land on the same outcome, so the per-case branch above is gone:
/// this asserts only `found == Some(rail_stop)`, regardless of whether
/// the counts match.
#[test]
fn focus_stays_on_the_rail_item_after_it_navigates_to_any_page() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("rail-focus-restoration-count");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    struct Case {
        label: &'static str,
        rail_stop: usize,
        page: NavPage,
    }

    let cases = [
        Case {
            label: "Cache",
            rail_stop: 1,
            page: NavPage::Cache,
        },
        Case {
            label: "Settings",
            rail_stop: 2,
            page: NavPage::Settings,
        },
    ];

    for case in cases {
        let mut app = App::new().0;
        app.setup.finished = true;

        let size = Size::new(1280.0, 720.0);
        let before_total = {
            let element = app.view();
            let (mut renderer, mut raw) = build(element, size);
            redraw(&mut renderer, &mut raw);
            let mut probe = FocusProbe {
                index: 0,
                found: None,
            };
            raw.operate(&renderer, &mut probe);
            probe.index
        };

        let (messages, mut renderer, cache) = tap_enter_at(&app, case.rail_stop);
        for message in messages {
            let _ = app.update(message);
        }
        assert_eq!(
            app.nav_page, case.page,
            "[{}] pressing rail stop {} must navigate there",
            case.label, case.rail_stop
        );

        let element = app.view();
        let mut raw = UserInterface::build(element, size, cache, &mut renderer);
        redraw(&mut renderer, &mut raw);
        let mut after_probe = FocusProbe {
            index: 0,
            found: None,
        };
        raw.operate(&renderer, &mut after_probe);
        let after_total = after_probe.index;
        let found = after_probe.found;

        eprintln!(
            "=== [{}] total focus targets: Explorer={before_total}, {:?}={after_total}, \
             focus found={found:?} (T101: the counts no longer have to match for focus \
             to be kept) ===",
            case.label, case.page
        );

        assert_eq!(
            found,
            Some(case.rail_stop),
            "[{}] T101 (snora 0.69 guide §6): \"A tab or side bar item keeps focus after \
             it switches the view … whatever the page gained or lost.\" This replaces \
             0.65's RFC-120 count-matching restore for exactly this case - focus must be \
             kept on the rail item that was pressed, whether or not the before/after \
             total (Explorer={before_total} vs {:?}={after_total}) matches. Found \
             {found:?} instead of Some({}).",
            case.label,
            case.page,
            case.rail_stop
        );
    }

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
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

/// Mirrors `focus_after_setup_tab.rs`'s own `drive_to_completion` (see
/// that file's doc comment for why): `sequential_focus` - the exact
/// operation `snora::keyboard::traverse`'s own `Task` wraps
/// (`snora-0.65.0/src/keyboard.rs:239-255`) - is built the two-pass way
/// (`operation::then`, `snora-interaction-0.65.0/src/sequence.rs:
/// 138-155`); a single `raw.operate` call only runs the first ("Look")
/// pass and never actually moves focus. This drives the `Outcome::Chain`
/// it returns through to completion.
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

/// T087 rework (review 202 round 2, R8): the real-window symptom (one
/// Tab after Enter on the Settings rail item lands back on Explorer,
/// stop 0) reproduced headlessly end to end on 0.65: focus was
/// genuinely lost right after `NavTo(Settings)` (confirmed `None`, not
/// merely invisible - see `focus_stays_on_the_rail_item_after_it_
/// navigates_to_any_page` above for *why*, traced into
/// `snora-interaction-0.65.0/src/inert.rs`'s RFC-120 removal-tracking),
/// and with nothing focused and nothing marked, `snora_interaction::
/// sequence::target` (`sequence.rs:120-133`) resolved a forward Tab to
/// stop 0 - exactly what the real window showed. Goes one step further
/// than the test above: after checking whether focus stayed on the
/// rail item right after `NavTo(Settings)`, it drives one real Tab
/// (`sequential_focus`, via `drive_to_completion` above - the same
/// technique `focus_after_setup_tab.rs` already uses, for the same
/// reason: `app.update`'s returned `Task` cannot be run by this
/// harness) and reads where focus lands.
///
/// **T101 (snora 0.69): both assertions below now expect the opposite
/// of 0.65's behaviour, because snora fixed it, not because arama's
/// tree shape changed.** Run unmodified against 0.69 first (review
/// package evidence) to confirm it still failed with the 0.65-era
/// expectations below - it did: `focus_right_after_nav` came back
/// `Some(2)` where the old assertion required `None`. The 0.68 → 0.69
/// guide §6's unconditional "keeps focus … whatever the page gained or
/// lost" means focus now stays on the rail's Settings item right after
/// the navigation, so the next Tab reaches the first Settings tab
/// button (stop 3, General) instead of falling back to stop 0.
#[test]
fn focus_after_the_rail_navigates_to_settings_then_one_tab() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("focus-continuity-rail-settings");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    assert_eq!(
        app.nav_page,
        NavPage::Explorer,
        "must start on Explorer, or pressing stop 2 (Settings) is not a real navigation"
    );

    const RAIL_SETTINGS_ITEM: usize = 2;
    let (messages, mut renderer, cache) = tap_enter_at(&app, RAIL_SETTINGS_ITEM);
    eprintln!("=== Enter on rail stop {RAIL_SETTINGS_ITEM} -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::NavTo(NavPage::Settings))),
        "pressing the rail's Settings item must publish NavTo(Settings) - got {messages:?}"
    );
    for message in messages {
        let _ = app.update(message);
    }
    assert_eq!(
        app.nav_page,
        NavPage::Settings,
        "the app must now be on Settings"
    );

    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let mut raw = UserInterface::build(element, size, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let focus_right_after_nav = current_focus_index(&renderer, &mut raw);
    eprintln!(
        "=== focus right after NavTo(Settings), before any Tab -> {focus_right_after_nav:?} \
         (expected Some({RAIL_SETTINGS_ITEM}) on 0.69 - kept, not lost) ==="
    );

    let op = snora_interaction::sequential_focus::<()>(true);
    drive_to_completion(&renderer, &mut raw, op);

    let focus_after_one_tab = current_focus_index(&renderer, &mut raw);
    eprintln!(
        "=== focus after one Tab following NavTo(Settings) -> {focus_after_one_tab:?} \
         (expected Some({}), the first Settings tab button) ===",
        RAIL_SETTINGS_ITEM + 1
    );

    assert_eq!(
        focus_right_after_nav,
        Some(RAIL_SETTINGS_ITEM),
        "T101 (snora 0.69 guide §6): focus must now be KEPT on the rail's Settings item \
         right after NavTo(Settings) replaces the Explorer body - snora's own RFC-120 \
         count-matching restore (0.65's behaviour, this test's own prior expectation) is \
         replaced by 0.69's unconditional \"keeps focus … whatever the page gained or \
         lost\". Found {focus_right_after_nav:?} instead of Some({RAIL_SETTINGS_ITEM}). If \
         this now fails, snora changed something again; update this test and its doc \
         comment to match, per handoff T101 §6.8."
    );
    assert_eq!(
        focus_after_one_tab,
        Some(RAIL_SETTINGS_ITEM + 1),
        "with focus kept on the rail's Settings item, the next Tab must reach the first \
         Settings tab button (stop {}, General) - the real-window walk's own acceptance \
         criterion (handoff T101 §9: \"Enter on each rail item, then Tab, reaches that \
         page's first control\"). Found {focus_after_one_tab:?} instead.",
        RAIL_SETTINGS_ITEM + 1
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
///
/// **Review 203 R3: rewritten to observe `keeps_focus`, not to restore
/// focus itself.** The previous version called
/// `operation::focusable::focus(AI_TAB_BUTTON_ID)` on the carried-forward
/// frame and then checked focus landed there - proving only that the id
/// exists, which would hold even if `settings_dialog/view.rs`'s
/// `.keeps_focus(id)` did nothing at all. This version presses Enter,
/// applies the resulting `TabSelect(Ai)` message, builds the *next*
/// frame from the carried cache (exactly `focus_stays_on_the_rail_item_
/// after_it_navigates`'s own pattern above), and reads focus with
/// nothing applied afterward - if `keeps_focus` is doing nothing, this
/// must fail. It then drives one more Tab (the same
/// `drive_to_completion`/`sequential_focus` technique
/// `focus_after_the_rail_navigates_to_settings_then_one_tab` uses above)
/// and confirms it reaches File system (stop 5) - T087's R11 real-window
/// result (review 202), now held by `keeps_focus` rather than the
/// deleted `operation::focus(tab.button_id())` restore.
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
    const FILE_SYSTEM_TAB_BUTTON: usize = AI_TAB_BUTTON + 1;
    let (messages, mut renderer, cache) = tap_enter_at(&app, AI_TAB_BUTTON);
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

    // Build the next frame from the carried-forward cache and read focus
    // with NOTHING applied by hand - unlike the previous version of this
    // test, nothing here re-focuses `AI_TAB_BUTTON_ID` itself. If
    // `.keeps_focus(id)` (`settings_dialog/view.rs`) is not doing its
    // job, `found` comes back `None` or wrong, not `Some(AI_TAB_BUTTON)`.
    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let mut raw = UserInterface::build(element, size, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let found = current_focus_index(&renderer, &mut raw);
    eprintln!(
        "=== focus after TabSelect(Ai), nothing applied -> {found:?} (expected \
         Some({AI_TAB_BUTTON})) ==="
    );
    assert_eq!(
        found,
        Some(AI_TAB_BUTTON),
        "T101 (0.66 §2 keeps_focus; review 203 R3): the Ai tab button must keep focus on \
         its own, once its own content has replaced General's below the tab row, with \
         nothing applied after the carried-forward frame is rebuilt. Found {found:?} \
         instead of Some({AI_TAB_BUTTON})."
    );

    let op = snora_interaction::sequential_focus::<()>(true);
    drive_to_completion(&renderer, &mut raw, op);

    let found_after_tab = current_focus_index(&renderer, &mut raw);
    eprintln!(
        "=== focus after one Tab following TabSelect(Ai) -> {found_after_tab:?} (expected \
         Some({FILE_SYSTEM_TAB_BUTTON}), File system) ==="
    );
    assert_eq!(
        found_after_tab,
        Some(FILE_SYSTEM_TAB_BUTTON),
        "with focus kept on the Ai tab button, the next Tab must reach the File system \
         tab button (stop {FILE_SYSTEM_TAB_BUTTON}) - T087's R11 real-window result \
         (review 202: Enter on AI, then Tab, reaches File system), now held by \
         `keeps_focus` instead of the deleted restore. Found {found_after_tab:?} instead."
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
