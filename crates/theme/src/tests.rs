use super::*;
use std::sync::Mutex;

mod ring_contrast;

// T086 §6.7: shared with the `ring_contrast` child module, which also
// calls `set_theme` and must not race these tests over the same global
// `THEME_ID`. Private (not `pub(crate)`): `ring_contrast` is a child of
// this module, so it reaches this item through ordinary Rust visibility
// without any widening.
static THEME_TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn iced_theme_uses_snora_palette_for_each_preset() {
    let _guard = THEME_TEST_LOCK.lock().unwrap();
    for preset in ThemePreset::all() {
        set_theme(*preset);

        let expected = iced_palette_from_tokens(&tokens_for_preset(*preset));
        let actual = iced_theme().palette();

        assert_eq!(actual, expected);
    }
}

#[test]
fn high_contrast_presets_do_not_fall_back_to_builtin_palettes() {
    let _guard = THEME_TEST_LOCK.lock().unwrap();
    set_theme(ThemePreset::HighContrastLight);
    assert_ne!(iced_theme().palette(), theme::Palette::LIGHT);

    set_theme(ThemePreset::HighContrastDark);
    assert_ne!(iced_theme().palette(), theme::Palette::DARK);
}

/// RFC 052 §2.1: every role scales by the same factor, and
/// `line_height` never changes - it is already relative to `size`.
#[test]
fn text_scale_scales_every_typography_role_and_leaves_line_height_alone() {
    let _guard = THEME_TEST_LOCK.lock().unwrap();
    let unscaled = tokens_for_preset(ThemePreset::Light).typography;

    for scale in TextScale::all() {
        set_text_scale(*scale);
        let scaled = tokens().typography;
        let factor = scale.factor();

        for (unscaled_role, scaled_role) in [
            (unscaled.body, scaled.body),
            (unscaled.body_small, scaled.body_small),
            (unscaled.label, scaled.label),
            (unscaled.title, scaled.title),
            (unscaled.heading, scaled.heading),
            (unscaled.display, scaled.display),
        ] {
            assert_eq!(scaled_role.size, unscaled_role.size * factor);
            assert_eq!(scaled_role.line_height, unscaled_role.line_height);
        }
    }

    set_text_scale(TextScale::default());
}

/// The exact numbers `App::settings()` derives `default_text_size`
/// from - stated plainly, matching `arama-env`'s own
/// `text_scale_factors_and_default` test.
#[test]
fn text_scale_resulting_body_px_per_step() {
    let _guard = THEME_TEST_LOCK.lock().unwrap();
    set_theme(ThemePreset::Light);

    set_text_scale(TextScale::Default);
    assert_eq!(tokens().typography.body.size, 16.0);
    set_text_scale(TextScale::Large);
    assert_eq!(tokens().typography.body.size, 20.0);
    set_text_scale(TextScale::Larger);
    assert_eq!(tokens().typography.body.size, 24.0);

    set_text_scale(TextScale::default());
}

/// T064 (handoff condition 3, WCAG 1.4.11 non-text contrast): the
/// side-bar rail's active-item fill (`snora::style::
/// sidebar_active_color`, `extended_palette().primary.strong.color`,
/// derived by iced from the theme rather than a token value read
/// directly) against the rail's own unselected background
/// (`extended_palette().background.base.color`, the same baseline
/// `snora-widgets`' own `sidebar_button_style_text_meets_aa` test
/// uses for its non-active case), for each of arama's four presets.
/// 1.4.11 floors non-text UI-component contrast at 3:1, looser than
/// 1.4.3's 4.5:1 for body text.
#[test]
fn side_bar_active_fill_meets_wcag_1_4_11_non_text_contrast_every_preset() {
    let _guard = THEME_TEST_LOCK.lock().unwrap();

    fn as_design_color(c: iced::Color) -> snora::design::Color {
        snora::design::Color::rgba(c.r, c.g, c.b, c.a)
    }

    for preset in ThemePreset::all() {
        set_theme(*preset);
        let theme = iced_theme();
        let active_fill = as_design_color(snora::style::sidebar_active_color(&theme));
        let page_background = as_design_color(theme.extended_palette().background.base.color);
        let ratio = snora::design::contrast::contrast_ratio(active_fill, page_background);
        eprintln!(
            "=== T064 side-bar active-fill contrast: {preset:?} = {ratio:.2}:1 \
             (WCAG 1.4.11 floor 3.0) ==="
        );

        assert!(
            ratio >= 3.0,
            "{preset:?}: the side bar's active-item fill contrasts {ratio:.2}:1 \
             against the page background, below WCAG 1.4.11's 3:1 floor for \
             non-text UI components"
        );
    }

    set_theme(ThemePreset::default());
}

/// T077 (RFC 052 §4, WCAG 1.4.3): `primary`'s own `Disabled` arm
/// (`disabled_alpha`, ×0.45 on both fill and text, in
/// `snora-style`) measured 1.49-1.83:1 across the four presets
/// during development - confirmed before building the replacement
/// below, not re-asserted here since `primary_readable_when_
/// disabled` no longer uses that arm at all. This test covers what
/// the handoff asks for: the disabled button's own
/// label against its background, and the "unavailable" line's
/// colour (full-strength `text_primary`, the same role a plain
/// `text(...)` widget already resolves to with no `.style(...)`
/// override - see `iced_palette_from_tokens`) against the page.
/// Both read `tokens().palette.surface` directly, matching what
/// `primary_readable_when_disabled` and the page's own real
/// background (`iced_theme()`'s own `background: to_iced_color(
/// palette.surface)` mapping) actually use - not
/// `palette.background`, a different, unused-for-rendering role.
#[test]
fn t077_disabled_button_and_unavailable_line_meet_wcag_1_4_3_every_preset() {
    use snora::design::contrast::contrast_ratio;
    let _guard = THEME_TEST_LOCK.lock().unwrap();

    for preset in ThemePreset::all() {
        set_theme(*preset);
        let t = tokens();
        let page = t.palette.surface;

        let disabled_style =
            primary_readable_when_disabled(&iced_theme(), button::Status::Disabled);
        let disabled_text = snora::design::Color::rgba(
            disabled_style.text_color.r,
            disabled_style.text_color.g,
            disabled_style.text_color.b,
            disabled_style.text_color.a,
        );
        let disabled_ratio = contrast_ratio(disabled_text, page);

        let unavailable_ratio = contrast_ratio(t.palette.text_primary, page);

        eprintln!(
            "=== T077 {preset:?}: disabled button label = {disabled_ratio:.2}:1, \
             unavailable line = {unavailable_ratio:.2}:1 (WCAG 1.4.3 floor 4.5) ==="
        );

        assert!(
            disabled_ratio >= 4.5,
            "{preset:?}: the disabled Similarity-pairs button's label contrasts \
             {disabled_ratio:.2}:1 against its background, below WCAG 1.4.3's 4.5:1"
        );
        assert!(
            unavailable_ratio >= 4.5,
            "{preset:?}: the unavailable line contrasts {unavailable_ratio:.2}:1 \
             against the page, below WCAG 1.4.3's 4.5:1"
        );
        assert!(
            disabled_style.background.is_none(),
            "{preset:?}: the disabled style must have no fill - WCAG 1.4.1, \
             \"off\" is marked by shape (the outline), not colour alone"
        );
    }

    set_theme(ThemePreset::default());
}
