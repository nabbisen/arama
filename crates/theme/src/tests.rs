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
    let _guard = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    for preset in ThemePreset::all() {
        set_theme(*preset);

        let expected = iced_palette_from_tokens(&tokens_for_preset(*preset));
        let actual = iced_theme().palette();

        assert_eq!(actual, expected);
    }
}

#[test]
fn high_contrast_presets_do_not_fall_back_to_builtin_palettes() {
    let _guard = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    set_theme(ThemePreset::HighContrastLight);
    assert_ne!(iced_theme().palette(), theme::Palette::LIGHT);

    set_theme(ThemePreset::HighContrastDark);
    assert_ne!(iced_theme().palette(), theme::Palette::DARK);
}

/// RFC 052 §2.1 / handoff T102 §6.5: every role scales by the same
/// factor (now read from snora's own `TextScale::factor`, through
/// `with_text_scale` - not arama's own `TextScale`, which no longer
/// carries a factor of its own), and `line_height` never changes - it
/// is already relative to `size`.
#[test]
fn text_scale_scales_every_typography_role_and_leaves_line_height_alone() {
    let _guard = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let unscaled = tokens_for_preset(ThemePreset::Light).typography;

    for scale in TextScale::all() {
        set_text_scale(*scale);
        let scaled = tokens().typography;
        let factor = text_scale_step(*scale).factor();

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
/// `text_scale_steps_and_default` test (handoff T102 §6.5: the type
/// must not change, only through the real `tokens()`/`with_text_scale`
/// path, not an arithmetic restatement).
#[test]
fn text_scale_resulting_body_px_per_step() {
    let _guard = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    set_theme(ThemePreset::Light);

    set_text_scale(TextScale::Default);
    assert_eq!(tokens().typography.body.size, 16.0);
    set_text_scale(TextScale::Large);
    assert_eq!(tokens().typography.body.size, 20.0);
    set_text_scale(TextScale::Larger);
    assert_eq!(tokens().typography.body.size, 24.0);

    set_text_scale(TextScale::default());
}

/// Handoff T102 §6.5: the hand-set-size helper (`arama_theme::scaled`,
/// used at every `.size(..)` on an icon inside a control and every
/// `.padding(..)` a view sets on a control by hand) returns its input
/// unchanged at `Default` and 1.5 times it at `Larger` - the same
/// factor `with_text_scale` itself applies to every text role, target
/// floor, icon and ring width, so a hand-set size grows in step with
/// them (WCAG 2.5.8).
#[test]
fn scaled_returns_its_input_at_default_and_one_point_five_times_it_at_larger() {
    let _guard = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    set_theme(ThemePreset::Light);

    set_text_scale(TextScale::Default);
    assert_eq!(scaled(14.0), 14.0);
    set_text_scale(TextScale::Larger);
    assert_eq!(scaled(14.0), 21.0);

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
    let _guard = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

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

/// T102 §6.10 (snora 0.74, RFC-151): arama's own T077 readable-disabled
/// style (`primary_readable_when_disabled`, which measured the fix
/// before this test) is deleted - `arama_theme::primary`'s `Disabled`
/// arm now comes straight from `snora-style`'s own `disabled` helper
/// (no fill, the palette's `border` edge, a `text_muted` label at full
/// strength, and the slash `snora-interaction` draws across the
/// control). This test covers what the handoff still asks for: the
/// disabled button's own label against its background, and the
/// "unavailable" line's colour (full-strength `text_primary`, the same
/// role a plain `text(...)` widget already resolves to with no
/// `.style(...)` override - see `iced_palette_from_tokens`) against the
/// page. Both read `tokens().palette.surface` directly, matching the
/// page's own real background (`iced_theme()`'s own
/// `background: to_iced_color(palette.surface)` mapping) - not
/// `palette.background`, a different, unused-for-rendering role.
#[test]
fn disabled_button_and_unavailable_line_meet_wcag_1_4_3_every_preset() {
    use snora::design::contrast::contrast_ratio;
    let _guard = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    for preset in ThemePreset::all() {
        set_theme(*preset);
        let t = tokens();
        let page = t.palette.surface;

        let disabled_style = primary(&iced_theme(), button::Status::Disabled);
        let disabled_text = snora::design::Color::rgba(
            disabled_style.text_color.r,
            disabled_style.text_color.g,
            disabled_style.text_color.b,
            disabled_style.text_color.a,
        );
        let disabled_ratio = contrast_ratio(disabled_text, page);

        let unavailable_ratio = contrast_ratio(t.palette.text_primary, page);

        eprintln!(
            "=== T102 {preset:?}: disabled button label = {disabled_ratio:.2}:1, \
             unavailable line = {unavailable_ratio:.2}:1 (WCAG 1.4.3 floor 4.5), \
             background={:?} ===",
            disabled_style.background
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
        // T102 (found by actually running this test - never reached before
        // in this task's own gate checks, since `cargo test`'s default
        // fail-fast-across-targets stopped at an earlier failing crate
        // every time): snora's own `disabled` style
        // (`snora-style-0.74.0/src/button.rs`) encodes "no fill" as
        // `Some(Color::TRANSPARENT.into())`, not `None` - `.is_none()`
        // rejects every preset outright regardless of what is actually
        // drawn. A transparent fill and no fill at all render
        // identically, so the real property to check is that any
        // `Background::Color` present is fully transparent (alpha 0) -
        // a `Gradient` background would not be "no fill" either way, so
        // that case still fails outright.
        let has_no_visible_fill = match disabled_style.background {
            None => true,
            Some(iced::Background::Color(c)) => c.a == 0.0,
            Some(iced::Background::Gradient(_)) => false,
        };
        assert!(
            has_no_visible_fill,
            "{preset:?}: the disabled style must have no fill - WCAG 1.4.1, \
             \"off\" is marked by shape (the border), not colour alone - \
             background={:?}",
            disabled_style.background
        );
    }

    set_theme(ThemePreset::default());
}
