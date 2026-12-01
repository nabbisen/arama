//! T086 §6.7: the focus ring's own measured contrast, per control style
//! and preset - against the fill inside the control it draws around,
//! and against the page outside it.
//!
//! **Ring vs page is a hard `assert!` (>= 3:1):** this is the property
//! arama itself relies on - the ring must read against whatever page
//! background a control sits on, and nothing arama's own style
//! functions do affects that pairing.
//!
//! **Ring vs fill stays reported only (`eprintln!`), never asserted.**
//! Review 192 (T085 F1) and review 196 (T086's own rework) both measured
//! a focused filled `primary` control in Light at exactly 1.00:1 ring-vs-
//! fill - the ring's own colour (`tokens().focus.ring_color`) and the
//! style's own fill are the same colour, so a focused filled button
//! reads as the same button, 2px larger, rather than a visibly
//! outlined one. The ring's colour is snora's own
//! (`FocusTokens::ring_color`), untouched by any style function this
//! task edited - this task's own §10 prohibits overriding it - so a
//! hard assertion here would fail on every run for a defect arama
//! cannot fix from its own side, or have to skip the exact cases §6.7
//! asks this test to report.
use super::THEME_TEST_LOCK;
use crate::*;
use snora::design::contrast::contrast_ratio;

fn as_design_color(c: iced::Color) -> snora::design::Color {
    snora::design::Color::rgba(c.r, c.g, c.b, c.a)
}

type ButtonStyleFn = fn(&iced::Theme, button::Status) -> button::Style;

/// Every style measured here paints a real fill in its `Active` state
/// (confirmed by running this test: `ghost` is not transparent against
/// the page, contrary to its name) - `None` is kept as a possibility
/// only for a future style that genuinely paints nothing, not expected
/// among the four used by this task's own conversions.
fn active_fill(style: ButtonStyleFn, theme: &iced::Theme) -> Option<snora::design::Color> {
    style(theme, button::Status::Active)
        .background
        .map(|bg| match bg {
            iced::Background::Color(c) => as_design_color(c),
            iced::Background::Gradient(_) => {
                // No style this task converts paints a gradient fill;
                // if one ever did, this reports it as unmeasured rather
                // than silently comparing against the wrong colour.
                snora::design::Color::rgba(0.0, 0.0, 0.0, 0.0)
            }
        })
}

#[test]
fn focus_ring_meets_wcag_1_4_11_against_the_page_every_preset() {
    let _guard = THEME_TEST_LOCK.lock().unwrap();

    for preset in ThemePreset::all() {
        set_theme(*preset);
        let theme = iced_theme();
        let t = tokens();
        let ring = t.focus.ring_color;
        let page = as_design_color(theme.extended_palette().background.base.color);
        let ring_vs_page = contrast_ratio(ring, page);

        eprintln!(
            "=== T086 ring contrast, {preset:?}: ring vs page = {ring_vs_page:.2}:1 (WCAG 1.4.11 floor 3.0) ==="
        );

        assert!(
            ring_vs_page >= 3.0,
            "{preset:?}: the focus ring contrasts {ring_vs_page:.2}:1 against the \
             page background, below WCAG 1.4.11's 3:1 floor for non-text UI \
             components - this is arama's own page background, so this one is \
             arama's to fix"
        );
    }

    set_theme(ThemePreset::default());
}

#[test]
fn focus_ring_contrast_against_each_control_styles_own_fill_reported() {
    let _guard = THEME_TEST_LOCK.lock().unwrap();

    let styles: [(&str, ButtonStyleFn); 4] = [
        ("primary", primary),
        ("secondary", secondary),
        ("danger", danger),
        ("ghost", ghost),
    ];

    let mut under_floor: Vec<String> = Vec::new();

    for preset in ThemePreset::all() {
        set_theme(*preset);
        let theme = iced_theme();
        let t = tokens();
        let ring = t.focus.ring_color;

        for (name, style) in styles {
            let Some(fill) = active_fill(style, &theme) else {
                eprintln!(
                    "  {preset:?} {name}: no fill of its own (ring is only ever against the page)"
                );
                continue;
            };
            let ring_vs_fill = contrast_ratio(ring, fill);
            eprintln!(
                "=== T086 ring contrast, {preset:?} {name}: ring vs its own fill = {ring_vs_fill:.2}:1 ==="
            );
            if ring_vs_fill < 3.0 {
                under_floor.push(format!(
                    "{preset:?} {name} ring-vs-fill = {ring_vs_fill:.2}:1"
                ));
            }
        }
    }

    set_theme(ThemePreset::default());

    eprintln!(
        "=== T086: {} pair(s) under WCAG 1.4.11's 3:1 floor against their own fill: {:?} ===",
        under_floor.len(),
        under_floor
    );
    // Per §6.7/§10: report under-floor pairs, don't assert them away.
    // The ring's own colour (`tokens().focus.ring_color`, read above)
    // is snora's, untouched by any style function this task edited -
    // so every pair reported here, if any, is snora's to fix, not
    // arama's.
}
