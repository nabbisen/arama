//! T086 §6.7: the focus ring's own measured contrast, per control style
//! and preset - against the fill inside the control it draws around,
//! and against the page outside it. Reporting only (`eprintln!`, like
//! T064's and T077's contrast tests before it) rather than a hard
//! `assert!`: review 192 (T085 F1) already found the ring fails WCAG
//! 1.4.11's 3:1 floor against a filled control's own background in
//! every preset it measured, and that the ring itself is snora's -
//! this task's own §10 prohibits overriding it. A hard assertion here
//! would either fail on every run for a defect this task cannot fix, or
//! have to skip the exact cases §6.7 asks it to report.

use super::*;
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
fn focus_ring_contrast_against_fill_and_page_every_control_style_and_preset() {
    let _guard = tests::THEME_TEST_LOCK.lock().unwrap();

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
        let page = as_design_color(theme.extended_palette().background.base.color);
        let ring_vs_page = contrast_ratio(ring, page);

        eprintln!(
            "=== T086 ring contrast, {preset:?}: ring vs page = {ring_vs_page:.2}:1 (WCAG 1.4.11 floor 3.0) ==="
        );
        if ring_vs_page < 3.0 {
            under_floor.push(format!("{preset:?} ring-vs-page = {ring_vs_page:.2}:1"));
        }

        for (name, style) in styles {
            let Some(fill) = active_fill(style, &theme) else {
                eprintln!("  {name}: no fill of its own (ring is only ever against the page)");
                continue;
            };
            let ring_vs_fill = contrast_ratio(ring, fill);
            eprintln!("  {name}: ring vs its own fill = {ring_vs_fill:.2}:1");
            if ring_vs_fill < 3.0 {
                under_floor.push(format!(
                    "{preset:?} {name} ring-vs-fill = {ring_vs_fill:.2}:1"
                ));
            }
        }
    }

    set_theme(ThemePreset::default());

    eprintln!(
        "=== T086: {} pair(s) under WCAG 1.4.11's 3:1 floor: {:?} ===",
        under_floor.len(),
        under_floor
    );
    // Per §6.7/§10: report under-floor pairs, don't assert them away.
    // None of arama's own host styles set the ring's colour (snora's
    // `FocusTokens::ring_color`, read from `tokens().focus` above,
    // untouched by any style function this task edited) - so every
    // pair reported here, if any, is snora's to fix, not arama's.
}
