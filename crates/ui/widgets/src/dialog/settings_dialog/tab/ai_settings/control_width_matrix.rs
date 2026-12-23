//! T102 round 2 (review 207, R5): the 3 of 38 §6.11 sites that need
//! this crate's own `pub(crate)` state (`AiSettings::set_ffmpeg_outcome`,
//! and a direct struct literal for `wav2vec2_state` - no equivalent
//! setter exists for that field, confirmed by `grep -n "wav2vec2_state ="`
//! in `update.rs`: always a private, in-module assignment, never a
//! method call from outside), invisible to `app/src/core/tests/
//! control_width_matrix.rs` (a different crate). That file measures the
//! other 35 sites through the real `App`; this one measures these 3
//! through `AiSettings::view()` directly, the same "through the real
//! view, not a capture" standard, just without the whole `App` around
//! it (nothing above `AiSettings` affects these controls' own width).

use arama_sidecar::media::video::video_engine::discovery::{FfmpegDiscoveryOutcome, PairIssue};

use super::{AiSettings, FfmpegLocationPreference, ModelCapabilityState};

/// Mirrors every other headless test file's own build plumbing
/// (`app/src/core/tests/tab_stop_inventory.rs`, `.../layout_probe.rs`),
/// duplicated here rather than imported since this is a different
/// crate (`arama-ui-widgets`, not `arama`/`app`). No icon font needed -
/// every one of this file's own three sites is a plain text label, not
/// an icon glyph (unlike `GeneralSettings`'s sub-dir-depth arrows or
/// the Cache page's icon-only buttons, measured in `app`'s own
/// `control_width_matrix.rs` instead, where the Lucide font is already
/// loaded via `App::settings()`).
fn width_of(element: iced::Element<'_, super::message::Message>, content: &str) -> Option<f32> {
    use iced_test::core::Font;
    use iced_test::core::renderer::Headless;
    use iced_test::runtime::{UserInterface, user_interface};

    let default_font = Font::with_name("Fira Sans");
    let mut renderer =
        iced_test::futures::futures::executor::block_on(iced_test::renderer::Renderer::new(
            default_font,
            iced::Pixels(16.0),
            std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
        ))
        .expect("create new headless renderer");
    let size = iced_test::core::Size::new(1280.0, 720.0);
    let mut raw = UserInterface::build(
        element,
        size,
        user_interface::Cache::default(),
        &mut renderer,
    );
    let _ = raw.update(
        &[iced_test::core::Event::Window(
            iced_test::core::window::Event::RedrawRequested(iced_test::core::time::Instant::now()),
        )],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );

    let collected: std::sync::Arc<std::sync::Mutex<Option<f32>>> =
        std::sync::Arc::new(std::sync::Mutex::new(None));
    let target = content.to_string();
    let found = collected.clone();
    raw.operate(
        &renderer,
        &mut iced_test::core::widget::operation::black_box::<super::message::Message, _>(
            &mut TextWidth {
                target,
                last_focusable: None,
                found,
            },
        ),
    );
    std::sync::Arc::try_unwrap(collected)
        .expect("no other reference survives")
        .into_inner()
        .unwrap()
}

/// T102 round 2 (review 207, R5): must pair with the *preceding*
/// `Operation::focusable`'s own outer bounds, not the text node's own
/// intrinsic glyph-shape bounds - the same technique `app/src/core/
/// tests/control_width_matrix.rs`'s own `WidthProbe` uses, and for the
/// same reason: a `Shrink`-sized button's own label glyphs never
/// change width when the button grows to reserve slash room, only the
/// button's own outer bounds does. A first version of this file
/// measured the text node's own bounds directly and got a materially
/// different (smaller, label-only) number for every site - caught by
/// comparing against this file's own sibling table before trusting
/// the result, not assumed consistent.
struct TextWidth {
    target: String,
    last_focusable: Option<iced_test::core::Rectangle>,
    found: std::sync::Arc<std::sync::Mutex<Option<f32>>>,
}

impl<T> iced_test::core::widget::Operation<T> for TextWidth {
    fn traverse(
        &mut self,
        operate: &mut dyn FnMut(&mut dyn iced_test::core::widget::Operation<T>),
    ) {
        operate(self);
    }

    fn focusable(
        &mut self,
        _id: Option<&iced_test::core::widget::Id>,
        bounds: iced_test::core::Rectangle,
        _state: &mut dyn iced_test::core::widget::operation::Focusable,
    ) {
        self.last_focusable = Some(bounds);
    }

    fn text(
        &mut self,
        _id: Option<&iced_test::core::widget::Id>,
        _bounds: iced_test::core::Rectangle,
        text: &str,
    ) {
        if text == self.target {
            if let Some(b) = self.last_focusable {
                *self.found.lock().unwrap() = Some(b.width);
            }
        }
    }

    fn finish(&self) -> iced_test::core::widget::operation::Outcome<T> {
        iced_test::core::widget::operation::Outcome::None
    }
}

/// Site 21 (`view.rs:21`): the *Load* button under "clip model missing"
/// - shown whenever `clip::model().ready()` is `false`, which it always
/// is in this headless test environment (no real model download
/// happens here, matching `wav2vec2`'s own default-`Missing` reasoning
/// right below `AiSettings::default()`'s own doc-adjacent code).
#[test]
fn clip_load_button_width() {
    let settings = AiSettings::default();
    let w = width_of(settings.view(), &arama_i18n::t("settings.ai.clip_load"));
    eprintln!("ai_settings clip_load (words) width = {w:?}");
}

/// Site 49: the ffmpeg *Recheck* button, `FfmpegState::Missing` branch.
#[test]
fn ffmpeg_recheck_button_width_missing() {
    let mut settings = AiSettings::new(FfmpegLocationPreference::Auto);
    settings.set_ffmpeg_outcome(
        FfmpegLocationPreference::Auto,
        &FfmpegDiscoveryOutcome::Missing,
    );
    let w = width_of(
        settings.view(),
        &arama_i18n::t("settings.ai.ffmpeg_recheck"),
    );
    eprintln!("ai_settings ffmpeg_recheck/Missing (words) width = {w:?}");
}

/// Site 65: the same *Recheck* button content, reached through the
/// catch-all `state => ...` branch instead (any non-`Missing` failure
/// state) - `InvalidPair`, the same variant `presentation_tests.rs`'s
/// own existing test already uses for this purpose.
#[test]
fn ffmpeg_recheck_button_width_other_failure() {
    let mut settings = AiSettings::new(FfmpegLocationPreference::Auto);
    settings.set_ffmpeg_outcome(
        FfmpegLocationPreference::Auto,
        &FfmpegDiscoveryOutcome::InvalidPair(PairIssue::MissingMember),
    );
    let w = width_of(
        settings.view(),
        &arama_i18n::t("settings.ai.ffmpeg_recheck"),
    );
    eprintln!("ai_settings ffmpeg_recheck/other-failure (words) width = {w:?}");
}

/// Site 133: the wav2vec2 *Get* button, `Missing` branch - the default
/// state in this environment, forced explicitly anyway (struct-literal
/// override, available since this file lives inside `ai_settings`'s
/// own module tree) rather than relying on the ambient default, so
/// this test does not silently stop meaning what it says if a real
/// model ever becomes present on a future CI image.
#[test]
fn wav2vec2_get_button_width() {
    let settings = AiSettings {
        wav2vec2_state: ModelCapabilityState::Missing,
        ..AiSettings::new(FfmpegLocationPreference::Auto)
    };
    let w = width_of(settings.view(), &arama_i18n::t("settings.ai.wav2vec2_get"));
    eprintln!("ai_settings wav2vec2_get (words) width = {w:?}");
}

/// Site 147: the wav2vec2 *Retry* button, `Errored` branch.
#[test]
fn wav2vec2_retry_button_width() {
    let settings = AiSettings {
        wav2vec2_state: ModelCapabilityState::Errored("disk full".to_string()),
        ..AiSettings::new(FfmpegLocationPreference::Auto)
    };
    let w = width_of(
        settings.view(),
        &arama_i18n::t("settings.ai.wav2vec2_retry"),
    );
    eprintln!("ai_settings wav2vec2_retry (words) width = {w:?}");
}

/// Site 102 (`select_button`) and site 119 (`ffmpeg_clear`): both
/// always rendered regardless of `ffmpeg_state`/`wav2vec2_state` -
/// measured once, against the plain default state.
#[test]
fn always_present_button_widths() {
    let settings = AiSettings::default();
    // `width_of` only returns the first match for its own one label, so
    // each needs its own pass - `settings.view()` is cheap and pure,
    // called once per label rather than trying to share one `Element`.
    let select_w = width_of(settings.view(), &arama_i18n::t("settings.ai.ffmpeg_select"));
    let clear_w = width_of(settings.view(), &arama_i18n::t("settings.ai.ffmpeg_clear"));
    eprintln!("ai_settings select_ffmpeg_folder (words) width = {select_w:?}");
    eprintln!("ai_settings ffmpeg_clear (words) width = {clear_w:?}");
}
