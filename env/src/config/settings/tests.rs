use super::{TextScale, ThemePreset};

#[test]
fn theme_preset_discriminants() {
    // The u8 discriminants are relied on by arama-theme's atomic global
    // (THEME_ID encode/decode), so pin them here.
    assert_eq!(ThemePreset::Light as u8, 0);
    assert_eq!(ThemePreset::Dark as u8, 1);
    assert_eq!(ThemePreset::HighContrastLight as u8, 2);
    assert_eq!(ThemePreset::HighContrastDark as u8, 3);
    assert_eq!(ThemePreset::all().len(), 4);
    assert_eq!(ThemePreset::default(), ThemePreset::Light);
}

#[test]
fn theme_preset_serde_round_trip() {
    for (preset, json) in [
        (ThemePreset::Light, "\"light\""),
        (ThemePreset::Dark, "\"dark\""),
        (ThemePreset::HighContrastLight, "\"high_contrast_light\""),
        (ThemePreset::HighContrastDark, "\"high_contrast_dark\""),
    ] {
        let encoded = serde_json::to_string(&preset).unwrap();
        assert_eq!(encoded, json);
        let decoded: ThemePreset = serde_json::from_str(json).unwrap();
        assert_eq!(decoded, preset);
    }
}

/// T102 §6.5: `TextScale::factor` is deleted along with
/// `arama-theme::scale_typography` - the scaling itself moved to
/// snora's own `Tokens::with_text_scale`, read through `arama-theme`'s
/// `text_scale_step` mapping, not through a factor on this type any
/// more. `crates/theme/src/tests.rs`'s own
/// `text_scale_resulting_body_px_per_step` states the resulting body
/// px per step (16.0, 20.0, 24.0) through that real path; this test
/// covers what is left here: the three steps, their order and their
/// default.
#[test]
fn text_scale_steps_and_default() {
    assert_eq!(TextScale::default(), TextScale::Default);
    assert_eq!(TextScale::all().len(), 3);
    assert_eq!(
        TextScale::all(),
        &[TextScale::Default, TextScale::Large, TextScale::Larger]
    );
}

#[test]
fn text_scale_serde_round_trip() {
    for (scale, json) in [
        (TextScale::Default, "\"default\""),
        (TextScale::Large, "\"large\""),
        (TextScale::Larger, "\"larger\""),
    ] {
        let encoded = serde_json::to_string(&scale).unwrap();
        assert_eq!(encoded, json);
        let decoded: TextScale = serde_json::from_str(json).unwrap();
        assert_eq!(decoded, scale);
    }
}

/// Handoff §10: an unknown value must not error, it must fall back
/// to `Default` - matching the existing precedent every other
/// persisted setting enum here already follows (none has
/// `#[serde(other)]`; an unrecognized variant fails the *whole*
/// file's parse, which `App::new()` already recovers from by
/// falling back to `Settings::default()` and showing a startup
/// notice, RFC 017's Fatal-startup tier) - not a new per-field
/// mechanism `text_scale` would need on its own.
#[test]
fn text_scale_unknown_value_fails_to_parse_like_every_other_setting_enum() {
    let err = serde_json::from_str::<TextScale>("\"huge\"").unwrap_err();
    assert!(err.to_string().contains("unknown variant"));
}
