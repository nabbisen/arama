//! Review 198 (T093 rework, H1), part 1: the real-window walk left F6's
//! second press open ("which widget exactly, within the Body region").
//! This answers all five presses the rework asks for (F6 x4, then
//! Shift+F6 once) headlessly, by running the *real* focus-moving code
//! directly, not by re-deriving the answer from `App::update`.
//!
//! `snora::keyboard::focus_zone` (F6/Shift+F6's handler,
//! `snora-0.65.0/src/keyboard.rs:124-131`) wraps exactly one call to
//! `snora_interaction::zone_focus` in an opaque `iced::Task`
//! (`iced_runtime::task::effect(iced_runtime::Action::widget(...))`) -
//! and `iced_test::Simulator` has no method that runs a `Task` in
//! process (`tests.rs`'s own note above the removed
//! `tier_2_f6_moves_focus_zone_through_real_app_update` explains why,
//! and cites reading `iced_test-0.14.0/src/simulator.rs`'s full public
//! API to confirm it). The `Task` is only a vehicle for `zone_focus`'s
//! own `Operation`, though, and an `Operation` *can* be run directly
//! against a `UserInterface` built from the real `App::view()` - the
//! exact technique `tab_stop_inventory.rs`/`enter_key_activation.rs`
//! already use. So this test calls `snora_interaction::zone_focus`
//! itself (the exact function, exact pinned version - `=0.65.0` already
//! locked via `snora`'s own dependency, confirmed in `Cargo.lock`) and
//! runs it with `UserInterface::operate`, bypassing only the `Task`
//! wrapper that an in-process test cannot run - not the real focus-
//! moving logic itself.

use super::*;
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Font, Size};
use iced_test::runtime::{UserInterface, user_interface};

type Renderer = iced_test::renderer::Renderer;

/// Mirrors `tab_stop_inventory::build`/`enter_key_activation::build`
/// exactly (see either module's own doc comment for where this
/// construction comes from; duplicated here for the same reason they
/// duplicate it from each other - each file's copy is private).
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

/// The four region container ids `snora::keyboard::focus_zone` itself
/// passes to `zone_focus` (`snora-0.65.0/src/keyboard.rs:125-128`,
/// `identifiers.rs:94-107`) - string literals, not the crate's own
/// consts (`pub(crate)`, unreachable from here), the same way
/// `tests.rs`'s `snora_skeleton_regions_resolve_to_their_own_identifiers`
/// already names them.
const REGIONS: [&str; 4] = [
    "snora-header",
    "snora-sidebar",
    "snora-body",
    "snora-footer",
];

fn region_name(region: Option<usize>) -> &'static str {
    match region {
        Some(0) => "header",
        Some(1) => "sidebar",
        Some(2) => "body",
        Some(3) => "footer",
        Some(_) => "(unknown region index)",
        None => "(no region)",
    }
}

/// What the probe found: the focused stop's position in traversal order
/// (the same order Tab visits, so it is comparable with
/// `tab_stop_inventory.rs`'s own counts), its `Id` if it carries one,
/// and which of the four regions it is in. `id` is printed (via
/// `{:?}` in every `eprintln!` below) but never asserted on: every
/// focusable control the real run produced carries only an iced-
/// assigned `Id::Unique(..)`, not a custom one (none of the rail
/// items, the aside toggle, or the thumbnail-size slider ever calls
/// `.id(...)` - confirmed by reading `app/src/core/view.rs`,
/// `crates/ui/layout/src/footer/view.rs`), so it cannot name anything;
/// `index` and `region` do that instead.
#[derive(Debug, Clone)]
struct Found {
    index: usize,
    #[allow(dead_code)]
    id: Option<Id>,
    region: Option<usize>,
}

/// A read-only `Operation`: reports which focus target (if any)
/// `is_focused()` right now, by the same region-tracking technique
/// `snora_interaction::zones::Look` uses internally (`container`/
/// `traverse` track which of the four region ids the walk is currently
/// inside; `focusable` reads `state.is_focused()` without changing it).
/// Unlike `zones::Look`, this never acts - `finish` always returns
/// `Outcome::None`, so running it can never move focus itself.
struct FocusProbe {
    regions: [Id; 4],
    pending: Option<usize>,
    stack: Vec<Option<usize>>,
    index: usize,
    found: Option<Found>,
}

impl FocusProbe {
    fn new() -> Self {
        Self {
            regions: REGIONS.map(Id::new),
            pending: None,
            stack: Vec::new(),
            index: 0,
            found: None,
        }
    }
}

impl Operation<()> for FocusProbe {
    fn container(&mut self, id: Option<&Id>, _bounds: Rectangle) {
        self.pending = id.and_then(|id| self.regions.iter().position(|r| r == id));
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        self.stack.push(self.pending.take());
        operate(self);
        self.stack.pop();
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            let region = self.stack.iter().rev().find_map(|z| *z);
            self.found = Some(Found {
                index: self.index,
                id: id.cloned(),
                region,
            });
        }
        self.index += 1;
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn current_focus(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Option<Found> {
    let mut probe = FocusProbe::new();
    raw.operate(renderer, &mut probe);
    probe.found
}

/// `zone_focus` (like `sequential_focus`) is built with `operation::then`
/// (`snora-interaction-0.65.0/src/zones.rs:200-220`): a two-pass
/// `Operation` whose first pass ("Look") returns `Outcome::Chain(Act)`
/// from `finish()` rather than running the second pass ("Act", the one
/// that actually calls `state.focus()`) itself. Nothing in `iced_core`'s
/// `widget.rs`/`iced_runtime`'s `user_interface.rs` resolves a `Chain`
/// outcome automatically (confirmed by reading both - neither names
/// `Outcome::Chain` at all) - the caller of `UserInterface::operate`
/// (here, this test) is the one responsible for calling `.finish()` and
/// re-running `operate` with the chained operation until it stops
/// chaining. A single `raw.operate(&renderer, &mut op)` therefore only
/// ever completes the "Look" pass and never moves focus at all - this
/// drives it all the way through.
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

/// Review 198, H1: from a fresh Explorer (nothing focused, nothing
/// clicked - rule 3 of `snora_interaction::zones`' own doc comment:
/// "with focus in no zone and no starting point in one... F6 goes to
/// the first zone that has a control, and Shift+F6 to the last"), press
/// F6 four times, then Shift+F6 once, and name the region and the
/// specific widget focus lands on after each - the two the real-window
/// walk could not pin down (F6's second press, and generally "is this
/// reproducible at all") and the two it already saw informally (steps
/// 1/3/4 and the Shift+F6 reversal).
#[test]
fn f6_four_times_then_shift_f6_from_a_fresh_explorer() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("focus-after-f6-cycle");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    // Defaults already match "fresh Explorer": `NavPage::Explorer`,
    // `aside_open: false` (app/src/core.rs:434,437) - no override needed.

    let size = Size::new(1280.0, 720.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);
    redraw(&mut renderer, &mut raw);

    assert!(
        current_focus(&renderer, &mut raw).is_none(),
        "a fresh Explorer must start with nothing focused, or this test's own \
         'fresh' premise is false"
    );

    let mut after_each_press = Vec::new();
    for (step, label, forward) in [
        (1, "F6", true),
        (2, "F6", true),
        (3, "F6", true),
        (4, "F6", true),
        (5, "Shift+F6", false),
    ] {
        // The real function, the real pinned version, run directly
        // against the real `App::view()` tree - see this file's own
        // doc comment for why `Task` is bypassed but this is not.
        let op = snora_interaction::zone_focus::<()>(REGIONS, forward);
        drive_to_completion(&renderer, &mut raw, op);

        let found = current_focus(&renderer, &mut raw);
        eprintln!("=== F6 probe, press {step} ({label}) -> {found:?} ===");
        after_each_press.push((step, label, found));
    }

    // What each press actually did, named by its position in the real
    // traversal order (the same order `tab_stop_inventory.rs` counts),
    // cross-checked against this exact fixture's own source:
    //
    // - index 0 = the side rail's first item (Explorer, active) -
    //   `app/src/core/view.rs`'s `side_bar` is built before `body`, so
    //   it is always traversed first; no custom `Id` of its own
    //   (`tab_stop_inventory.rs`'s own `assert_rail_is_first_three_stops`
    //   already establishes this).
    // - index 3 = the Explorer body's own first control: the aside
    //   open/close toggle icon button, the very first widget in
    //   `header_row` (`app/src/core/view.rs:96-106`), which is itself
    //   the first thing in the Body region's content
    //   (`column![header_row, tiling]`, `view.rs:139`) - after the 3
    //   rail stops, it is stop 3 (0-indexed).
    // - index 7 = the footer's only control: the thumbnail-size slider,
    //   the first (and only) focusable thing `Footer::view` builds
    //   (`crates/ui/layout/src/footer/view.rs:44-47`).
    //
    // (Stops 4-6 - the folder path field, the Folder button, and the
    // gallery's own single stop - exist too, but F6 never lands there:
    // it only ever lands on a zone's *first* control, never a later one
    // in the same zone - `snora_interaction::zones::zone_focus`'s own
    // doc comment, rule 1.)
    let expected = [
        (1, "F6", 0usize, Some(1usize)), // sidebar: rail Explorer item
        (2, "F6", 3, Some(2)),           // body: aside toggle button
        (3, "F6", 7, Some(3)),           // footer: thumbnail-size slider
        (4, "F6", 0, Some(1)),           // wraps: sidebar: rail Explorer item (same as #1)
        (5, "Shift+F6", 7, Some(3)),     // reverses #4: footer: thumbnail-size slider (same as #3)
    ];

    for ((step, label, found), (expected_step, expected_label, expected_index, expected_region)) in
        after_each_press.iter().zip(expected)
    {
        assert_eq!(
            *step, expected_step,
            "step ordering got out of sync with itself"
        );
        assert_eq!(
            *label, expected_label,
            "step ordering got out of sync with itself"
        );
        let found = found
            .as_ref()
            .unwrap_or_else(|| panic!("press {step} ({label}) must leave something focused"));
        assert_eq!(
            found.index,
            expected_index,
            "press {step} ({label}) must land on stop {expected_index} \
             (region {}) - landed on stop {} (region {}) instead",
            region_name(expected_region),
            found.index,
            region_name(found.region)
        );
        assert_eq!(
            found.region,
            expected_region,
            "press {step} ({label}) must land in the {} region - landed in {} instead",
            region_name(expected_region),
            region_name(found.region)
        );
    }

    eprintln!(
        "=== F6 probe summary: regions {:?}, indices {:?} ===",
        after_each_press
            .iter()
            .map(|(_, _, f)| region_name(f.as_ref().unwrap().region))
            .collect::<Vec<_>>(),
        after_each_press
            .iter()
            .map(|(_, _, f)| f.as_ref().unwrap().index)
            .collect::<Vec<_>>()
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
