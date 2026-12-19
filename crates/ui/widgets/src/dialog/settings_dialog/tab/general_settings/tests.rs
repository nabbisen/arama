//! T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`, handoff T105
//! §6.2-§6.3, §7): *Sub dir depth*'s two arrows, range 0-2.
//!
//! - ↑ pressed at depth 0 stays enabled afterward (depth becomes 1,
//!   still < 2) - a disclosure; `view.rs` declares `.keeps_focus` on ↑
//!   only at that depth.
//! - ↑ pressed at depth 1 disables **itself** (depth becomes 2) - a
//!   replacement; `update.rs` focuses ↓ explicitly instead, in the same
//!   `update`.
//! - ↓ pressed at depth 1 disables **itself** (depth becomes 0) - a
//!   replacement; `update.rs` focuses ↑ explicitly instead.
//! - ↓ pressed at depth 2 stays enabled afterward (depth becomes 1) -
//!   a disclosure, the mirror of ↑'s own at depth 0.
//!
//! Technique: `iced_test`'s `UserInterface` built directly from
//! `GeneralSettings::view()` (no full `App` needed - this control's
//! crate, `arama-ui-widgets`, owns the fix per handoff §11), focusing
//! each arrow **by id** (`operation::focusable::focus`, the same
//! primitive `app/src/core/tests/enter_key_activation.rs` already uses
//! for `Cache delete`), then reading focus after the next frame with
//! **nothing applied by hand** - the same technique
//! `app/src/core/tests/focus_continuity_after_activation.rs` uses for
//! the Settings tab buttons, generalized to read by id instead of by
//! position.
//!
//! Run first against unmodified `main` (`view.rs`/`update.rs` before
//! this task's changes) to confirm `depth_1_to_2_focuses_the_decrease_
//! arrow` and `depth_1_to_0_focuses_the_increase_arrow` fail there -
//! see the review package's evidence for the exact failure messages.
//! `depth_0_to_1_keeps_focus_on_the_increase_arrow` and `depth_2_to_1_
//! keeps_focus_on_the_decrease_arrow` also fail on `main` (no id, no
//! `keeps_focus` at all there).
//!
//! T105 rework (review 206 R1, R2):
//! - The disclosure cases' own "fails on `main`" evidence must show
//!   focus actually being lost after the press succeeds - not an id
//!   that cannot even be found to press in the first place (R1). The
//!   redone `main`-failure run gives each arrow a plain `.id(..)` in
//!   place of `.keeps_focus(..)` - nothing else - so the press itself
//!   still lands, and only the focus-after-the-next-frame check fails.
//! - The replacement cases below used to apply `operation::focusable::
//!   focus(successor)` to the post-press frame by hand and check that
//!   it lands - which proves the successor id exists and is reachable,
//!   not that `update()` actually returns a `Task` that moves focus
//!   there (`Task::none()` would have passed the old check too, R2).
//!   `focus_after_running_task` below runs the real `Task` `update()`
//!   returns (`crate::test_support::run_focus_task`, shared by every
//!   such test in this crate) and reads focus only after that - so
//!   these two now fail on `main` because `update()` returns `Task::
//!   none()` there, not because an id is unreachable.

use arama_env::target_media_type::TargetMediaType;
use arama_env::{TextScale, ThemePreset};
use arama_i18n::Locale;
use iced::Size;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome, focusable};
use iced_test::core::{Font, clipboard, mouse, time, window};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

use super::{GeneralSettings, message::Message};

type Renderer = iced_test::renderer::Renderer;

/// `ICED_TEST_BACKEND` (`.cargo/config.toml`: `tiny-skia`), the same
/// reasoning `similar_pairs_dialog/view/tests.rs`'s own
/// `headless_renderer` gives.
fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

fn settings_at_depth(depth: u8) -> GeneralSettings {
    GeneralSettings::new(
        &TargetMediaType::default(),
        depth,
        0.75,
        Locale::default(),
        ThemePreset::default(),
        TextScale::default(),
    )
}

fn build<'a>(
    element: impl Into<iced::Element<'a, Message, iced::Theme, Renderer>>,
    renderer: &mut Renderer,
) -> UserInterface<'a, Message, iced::Theme, Renderer> {
    UserInterface::build(
        element,
        Size::new(600.0, 600.0),
        user_interface::Cache::default(),
        renderer,
    )
}

fn redraw(renderer: &mut Renderer, raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>) {
    let _ = raw.update(
        &[iced_test::core::Event::Window(
            window::Event::RedrawRequested(time::Instant::now()),
        )],
        mouse::Cursor::Unavailable,
        renderer,
        &mut clipboard::Null,
        &mut Vec::new(),
    );
}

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

/// Focuses `target_id`, taps Enter, and returns the messages the
/// widget tree published together with the `Cache` the caller must
/// carry into the next frame - exactly `focus_continuity_after_
/// activation.rs`'s own `tap_enter_at`, generalized to focus by id.
fn tap_enter_on_id(
    settings: &GeneralSettings,
    target_id: &'static str,
) -> (Vec<Message>, Renderer, user_interface::Cache) {
    let mut renderer = headless_renderer();
    let element = settings.view(None);
    let mut raw = build(element, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let mut focus_op = focusable::focus::<Message>(Id::from(target_id));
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
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    let cache = raw.into_cache();
    (messages, renderer, cache)
}

/// Builds the next frame from the carried-forward cache (focus state
/// included) and reads which id, if any, is focused - nothing applied
/// by hand. Correct for the two *disclosure* cases below, where
/// `.keeps_focus` is the widget tree's own, automatic mechanism - no
/// `Task` needs to run for it to take effect.
fn focused_id_after_next_frame(
    settings: &GeneralSettings,
    mut renderer: Renderer,
    cache: user_interface::Cache,
) -> Option<Id> {
    let element = settings.view(None);
    let mut raw = UserInterface::build(element, Size::new(600.0, 600.0), cache, &mut renderer);
    redraw(&mut renderer, &mut raw);
    focused_id(&renderer, &mut raw)
}

/// For the two *replacement* cases below: unlike `.keeps_focus`
/// (automatic, widget-tree-level), `update.rs`'s fix is an explicit
/// `operation::focus(successor_id)` **returned as a `Task` from
/// `update()`** - review 206 R2: this must actually run that `Task`
/// (`crate::test_support::run_focus_task`, shared by every such test
/// in this crate), not hand-apply a stand-in focus operation, which
/// would prove only that the successor id exists and is reachable,
/// not that `update()` itself is what moves focus there. `message` is
/// applied to `settings` first (mirroring what the caller already does
/// for the disclosure cases, just not discarded here) so the `Task`
/// this returns is the real one the press produced.
fn focus_after_running_task(
    settings: &mut GeneralSettings,
    message: Message,
    mut renderer: Renderer,
    cache: user_interface::Cache,
) -> Option<Id> {
    let task = settings.update(message);

    let element = settings.view(None);
    let mut raw = UserInterface::build(element, Size::new(600.0, 600.0), cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let _ = crate::test_support::run_focus_task(task, &mut renderer, &mut raw);
    focused_id(&renderer, &mut raw)
}

#[test]
fn depth_0_to_1_keeps_focus_on_the_increase_arrow() {
    let mut settings = settings_at_depth(0);
    let (messages, renderer, cache) =
        tap_enter_on_id(&settings, GeneralSettings::SUB_DIR_DEPTH_INCREASE_ID);
    eprintln!("=== Enter on ↑ at depth 0 -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::SubDirDepthLimitChanged(1))),
        "pressing ↑ at depth 0 must publish SubDirDepthLimitChanged(1) - got {messages:?}"
    );
    for message in messages {
        let _ = settings.update(message);
    }

    let found = focused_id_after_next_frame(&settings, renderer, cache);
    eprintln!(
        "=== focus after ↑ 0 -> 1, nothing applied -> {found:?} (expected Some(increase)) ==="
    );
    assert_eq!(
        found,
        Some(Id::from(GeneralSettings::SUB_DIR_DEPTH_INCREASE_ID)),
        "T105: ↑ stays enabled after a press at depth 0 (a disclosure - it discloses ↓, \
         which was not a Tab stop at depth 0) and must keep its own focus. Found {found:?} \
         instead."
    );
}

#[test]
fn depth_1_to_2_focuses_the_decrease_arrow() {
    let mut settings = settings_at_depth(1);
    let (messages, renderer, cache) =
        tap_enter_on_id(&settings, GeneralSettings::SUB_DIR_DEPTH_INCREASE_ID);
    eprintln!("=== Enter on ↑ at depth 1 -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::SubDirDepthLimitChanged(2))),
        "pressing ↑ at depth 1 must publish SubDirDepthLimitChanged(2) - got {messages:?}"
    );
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::SubDirDepthLimitChanged(2)))
        .expect("asserted present above");

    let found = focus_after_running_task(&mut settings, message, renderer, cache);
    eprintln!(
        "=== focus after running ↑ 1 -> 2's own returned Task (↑ now disabled) -> {found:?} \
         (expected Some(decrease)) ==="
    );
    assert_eq!(
        found,
        Some(Id::from(GeneralSettings::SUB_DIR_DEPTH_DECREASE_ID)),
        "T105 (review 206 R2): ↑ disables itself at depth 2 - a replacement, not a disclosure \
         (`.keeps_focus` would do nothing for a control with no handler). `update.rs` must \
         return a `Task` that focuses ↓ explicitly instead, in the same update - and actually \
         running that real Task must land focus there. On unmodified main, `update.rs` \
         returns `Task::none()` for this transition, so nothing is focused. Found {found:?} \
         instead."
    );
}

#[test]
fn depth_1_to_0_focuses_the_increase_arrow() {
    let mut settings = settings_at_depth(1);
    let (messages, renderer, cache) =
        tap_enter_on_id(&settings, GeneralSettings::SUB_DIR_DEPTH_DECREASE_ID);
    eprintln!("=== Enter on ↓ at depth 1 -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::SubDirDepthLimitChanged(0))),
        "pressing ↓ at depth 1 must publish SubDirDepthLimitChanged(0) - got {messages:?}"
    );
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::SubDirDepthLimitChanged(0)))
        .expect("asserted present above");

    let found = focus_after_running_task(&mut settings, message, renderer, cache);
    eprintln!(
        "=== focus after running ↓ 1 -> 0's own returned Task (↓ now disabled) -> {found:?} \
         (expected Some(increase)) ==="
    );
    assert_eq!(
        found,
        Some(Id::from(GeneralSettings::SUB_DIR_DEPTH_INCREASE_ID)),
        "T105 (review 206 R2): ↓ disables itself at depth 0 - a replacement; `update.rs` must \
         return a `Task` that focuses ↑ explicitly instead, in the same update - and actually \
         running that real Task must land focus there. On unmodified main, `update.rs` \
         returns `Task::none()` for this transition, so nothing is focused. Found {found:?} \
         instead."
    );
}

#[test]
fn depth_2_to_1_keeps_focus_on_the_decrease_arrow() {
    let mut settings = settings_at_depth(2);
    let (messages, renderer, cache) =
        tap_enter_on_id(&settings, GeneralSettings::SUB_DIR_DEPTH_DECREASE_ID);
    eprintln!("=== Enter on ↓ at depth 2 -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::SubDirDepthLimitChanged(1))),
        "pressing ↓ at depth 2 must publish SubDirDepthLimitChanged(1) - got {messages:?}"
    );
    for message in messages {
        let _ = settings.update(message);
    }

    let found = focused_id_after_next_frame(&settings, renderer, cache);
    eprintln!(
        "=== focus after ↓ 2 -> 1, nothing applied -> {found:?} (expected Some(decrease)) ==="
    );
    assert_eq!(
        found,
        Some(Id::from(GeneralSettings::SUB_DIR_DEPTH_DECREASE_ID)),
        "T105: ↓ stays enabled after a press at depth 2 (a disclosure - it discloses ↑, \
         which was not a Tab stop at depth 2) and must keep its own focus. Found {found:?} \
         instead."
    );
}
