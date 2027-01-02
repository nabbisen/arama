//! T108 rework (review 208 round 3, R3): §6.5's "controls replaced by
//! another element" - the same 5 sites `control_width_matrix.rs` already
//! numbers (21, 49, 65, 133, 147: CLIP *Load*, ffmpeg *Recheck* from its
//! `Missing` and its catch-all failure branch, wav2vec2 *Get* and
//! *Retry*). None of the five carries an explicit `.id()` (confirmed by
//! reading `view.rs` directly - unlike `SELECT_FFMPEG_FOLDER_ID`'s own
//! `select_button`), so `iced_core::widget::operation::find_focused`
//! (which ignores any focused widget with no `Id`) cannot be used as
//! named literally; this uses the same position-based `FocusProbe`
//! pattern `app/src/core/tests/focus_after_setup_tab.rs` and
//! `dialog_focus_returns_on_close.rs` already use for the same reason,
//! adapted to this crate (`AiSettings` is not visible from `app`).
//!
//! Real `App::view()` is not needed here - nothing above `AiSettings`
//! affects these five controls' own presence or absence (the same
//! reasoning `control_width_matrix.rs`'s own doc comment gives).
//!
//! **Not tested here, and why:** the downloader's own third ffmpeg
//! *Recheck* site (`crates/ui/main/src/core/components/setup/downloader/
//! view.rs:85`, `ExternalRequired` branch) is a different dialog
//! entirely (the first-run Setup wizard, not the Settings dialog) and
//! is not one of the five `control_width_matrix.rs` numbers - left out
//! on that reading of "the five sites", not silently decided to be out
//! of scope; flagged in the round's own report for the architect to
//! confirm or correct.
//!
//! Procedure per site, mirroring one real `App` frame cycle exactly
//! (`UserInterface::build` -> `operate`/`update` -> `into_cache` -> a
//! fresh `build` with the new `view()` and the carried `Cache`, the
//! same sequence a real frame uses): build the view in the state that
//! shows the control, redraw, locate the control's own traversal index
//! by pairing with its label text (the same pairing
//! `control_width_matrix.rs`'s own `TextWidth` operation uses, just for
//! an index instead of a width), focus it directly (there is no click
//! simulation here - "send its message" is read as calling `update`
//! with the control's own message, the same way `on_press` would), send
//! the control's message, rebuild from the new `view()` with the old
//! `Cache` carried over, redraw, and report what is focused now.

use super::{AiSettings, FfmpegLocationPreference, ModelCapabilityState, message::Message};

use arama_sidecar::media::video::video_engine::discovery::{FfmpegDiscoveryOutcome, PairIssue};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome};
use iced_test::core::{Font, Size};
use iced_test::runtime::{UserInterface, user_interface};

type Renderer = iced_test::renderer::Renderer;

fn new_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::with_name("Fira Sans"),
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create new headless renderer")
}

fn build<'a>(
    element: impl Into<iced::Element<'a, Message, iced::Theme, Renderer>>,
    size: Size,
    cache: user_interface::Cache,
    renderer: &mut Renderer,
) -> UserInterface<'a, Message, iced::Theme, Renderer> {
    UserInterface::build(element, size, cache, renderer)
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

/// Pairs each `text()` node with the index of the `focusable()` that
/// last preceded it - the same pairing `control_width_matrix.rs`'s
/// `TextWidth` uses for bounds, here for a traversal index instead, to
/// locate a target label's own control without it carrying an `Id`.
struct LocateByLabel {
    target: String,
    current_index: usize,
    last_focusable_index: Option<usize>,
    found: Option<usize>,
}

impl LocateByLabel {
    fn new(target: &str) -> Self {
        Self {
            target: target.to_string(),
            current_index: 0,
            last_focusable_index: None,
            found: None,
        }
    }
}

impl Operation<()> for LocateByLabel {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, _state: &mut dyn Focusable) {
        self.last_focusable_index = Some(self.current_index);
        self.current_index += 1;
    }

    fn text(&mut self, _id: Option<&Id>, _bounds: Rectangle, text: &str) {
        if self.found.is_none()
            && text == self.target
            && let Some(index) = self.last_focusable_index
        {
            self.found = Some(index);
        }
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

/// Focuses exactly the focusable at `target`, unfocusing every other
/// one - the same "focus one, clear the rest" behavior
/// `iced_core::widget::operation::focus` gives for an `Id`, done here
/// by position instead.
struct FocusAt {
    target: usize,
    current: usize,
}

impl Operation<()> for FocusAt {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if self.current == self.target {
            state.focus();
        } else {
            state.unfocus();
        }
        self.current += 1;
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

/// What is focused right now, by traversal index and `Id` (if any) -
/// the same shape `focus_after_setup_tab.rs`'s own `FocusProbe` reports,
/// duplicated here rather than imported (different crate).
struct FocusProbe {
    index: usize,
    found: Option<(usize, Option<Id>)>,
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
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn current_focus(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Option<(usize, Option<Id>)> {
    let mut probe = FocusProbe {
        index: 0,
        found: None,
    };
    raw.operate(renderer, &mut probe);
    probe.found
}

/// Builds the first frame (the state that shows `label`), focuses that
/// control by its label, confirms the focus landed, sends `message`,
/// rebuilds with the result and the carried `Cache`, redraws, and
/// returns what is focused afterward - `None` if focus went nowhere.
fn press_and_report(
    mut settings: AiSettings,
    label: &str,
    message: Message,
) -> Option<(usize, Option<Id>)> {
    let size = Size::new(1280.0, 720.0);
    let mut renderer = new_renderer();

    let mut raw = build(
        settings.view(),
        size,
        user_interface::Cache::default(),
        &mut renderer,
    );
    redraw(&mut renderer, &mut raw);

    let mut locate = LocateByLabel::new(label);
    raw.operate(&renderer, &mut locate);
    let target_index = locate.found.unwrap_or_else(|| {
        panic!("label {label:?} not found in the built view - fixture is wrong")
    });

    let mut focus_at = FocusAt {
        target: target_index,
        current: 0,
    };
    raw.operate(&renderer, &mut focus_at);

    let before = current_focus(&renderer, &mut raw);
    assert_eq!(
        before.map(|(index, _)| index),
        Some(target_index),
        "setup failed: {label:?} (index {target_index}) is not reported as focused before the press"
    );

    // `raw` borrows `settings` for its whole lifetime (`view`'s return
    // type ties the `Element` to `&self`) - `into_cache` must end that
    // borrow before `settings` can be mutated below.
    let cache = raw.into_cache();
    let _ = settings.update(message);
    let mut raw = build(settings.view(), size, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    current_focus(&renderer, &mut raw)
}

/// Site 21: CLIP *Load* (`view.rs:21`, `Message::LoadStart`).
///
/// **Different from the other four, and this is the finding, not a
/// bug:** `Message::LoadStart`'s own `update` (`update.rs`) only sets
/// `self.message` to a "loading" string - it does not touch anything
/// the `clip` branch's own condition (`clip::model().ready()`, a
/// crate-external flag this headless `update` call never drives to
/// completion) depends on. So the *Load* button does **not** leave the
/// tree from this press alone; focus is expected to stay exactly where
/// it was, because the same widget is still there. This differs from
/// the other four sites, where the local state the view's own `match`
/// depends on flips synchronously inside `update` itself.
#[test]
fn clip_load_does_not_vanish_on_press_so_focus_stays() {
    let settings = AiSettings::default();
    let after = press_and_report(
        settings,
        &arama_i18n::t("settings.ai.clip_load"),
        Message::LoadStart,
    );
    eprintln!("clip_load (site 21): focus after press = {after:?}");
    assert!(
        after.is_some(),
        "CLIP Load's own update does not remove the button from the tree - focus must stay \
         somewhere (expected: the same button, now at index 0 again), got None"
    );
}

/// Site 49: ffmpeg *Recheck*, `FfmpegState::Missing` branch
/// (`Message::CheckFfmpeg`). `update` sets `ffmpeg_state` to `Checking`
/// synchronously, whose own branch has no button - the control leaves
/// the tree on this very press.
#[test]
fn ffmpeg_recheck_missing_vanishes_and_focus_lands_nowhere() {
    let mut settings = AiSettings::new(FfmpegLocationPreference::Auto);
    settings.set_ffmpeg_outcome(
        FfmpegLocationPreference::Auto,
        &FfmpegDiscoveryOutcome::Missing,
    );
    let after = press_and_report(
        settings,
        &arama_i18n::t("settings.ai.ffmpeg_recheck"),
        Message::CheckFfmpeg,
    );
    eprintln!("ffmpeg_recheck/Missing (site 49): focus after press = {after:?}");
    assert_eq!(
        after, None,
        "Recheck vanishes into the Checking branch's plain text on this press - focus must \
         land on nothing, got {after:?}"
    );
}

/// Site 65: ffmpeg *Recheck*, catch-all failure branch
/// (`Message::CheckFfmpeg`), reached through `InvalidPair` - the same
/// variant `presentation_tests.rs` and `control_width_matrix.rs` both
/// already use for this purpose.
#[test]
fn ffmpeg_recheck_other_failure_vanishes_and_focus_lands_nowhere() {
    let mut settings = AiSettings::new(FfmpegLocationPreference::Auto);
    settings.set_ffmpeg_outcome(
        FfmpegLocationPreference::Auto,
        &FfmpegDiscoveryOutcome::InvalidPair(PairIssue::MissingMember),
    );
    let after = press_and_report(
        settings,
        &arama_i18n::t("settings.ai.ffmpeg_recheck"),
        Message::CheckFfmpeg,
    );
    eprintln!("ffmpeg_recheck/other-failure (site 65): focus after press = {after:?}");
    assert_eq!(
        after, None,
        "Recheck vanishes into the Checking branch's plain text on this press - focus must \
         land on nothing, got {after:?}"
    );
}

/// Site 133: wav2vec2 *Get*, `Missing` branch (`Message::
/// GetWav2vec2Start`). `update` sets `wav2vec2_state` to `Downloading`
/// synchronously, whose own branch has no button.
#[test]
fn wav2vec2_get_vanishes_and_focus_lands_nowhere() {
    let settings = AiSettings {
        wav2vec2_state: ModelCapabilityState::Missing,
        ..AiSettings::new(FfmpegLocationPreference::Auto)
    };
    let after = press_and_report(
        settings,
        &arama_i18n::t("settings.ai.wav2vec2_get"),
        Message::GetWav2vec2Start,
    );
    eprintln!("wav2vec2_get (site 133): focus after press = {after:?}");
    assert_eq!(
        after, None,
        "Get vanishes into the Downloading branch's plain text on this press - focus must \
         land on nothing, got {after:?}"
    );
}

/// Site 147: wav2vec2 *Retry*, `Errored` branch (`Message::
/// GetWav2vec2Start` - the same message as *Get*; `update` does not
/// distinguish the two on entry, only on its own early-return check for
/// an already-`Downloading` state, which does not apply here).
#[test]
fn wav2vec2_retry_vanishes_and_focus_lands_nowhere() {
    let settings = AiSettings {
        wav2vec2_state: ModelCapabilityState::Errored("disk full".to_string()),
        ..AiSettings::new(FfmpegLocationPreference::Auto)
    };
    let after = press_and_report(
        settings,
        &arama_i18n::t("settings.ai.wav2vec2_retry"),
        Message::GetWav2vec2Start,
    );
    eprintln!("wav2vec2_retry (site 147): focus after press = {after:?}");
    assert_eq!(
        after, None,
        "Retry vanishes into the Downloading branch's plain text on this press - focus must \
         land on nothing, got {after:?}"
    );
}
