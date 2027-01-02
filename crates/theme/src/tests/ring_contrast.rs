//! T086 §6.7, rewritten by T101 (snora 0.69): the focus ring's own
//! measured contrast, per preset, against every surface arama puts a
//! focusable control on.
//!
//! **Both assertions below are hard (`assert!`), on every preset - no
//! "reported only" left in this file.** Until snora 0.68, a ring drawn
//! flush with its control had two neighbours: the page outside it and
//! the control's own fill inside it, and no one colour could clear 3:1
//! against both - measured here, on 0.65, at exactly 1.00:1 for a
//! focused `primary` button in Light (review 192/T085 F1; review 196/
//! T086's own rework; this file's own prior revision, deleted below,
//! asserted nothing about it and only reported it). 0.68 fixed this by
//! giving the ring a band of the surface between itself and its control
//! (`FocusTokens::ring_offset >= ring_width + 2`, the 0.68 guide §1) -
//! with the band, the ring has exactly one neighbour, the surface, which
//! is what its colour is chosen against. The two tests below assert that
//! the band is actually kept, and that the ring clears 3:1 against every
//! surface arama puts a control on - the page, and the dialog card
//! (`Settings, media focus, Confirm` per handoff T101 §6.3, though as of
//! this task `NavPage::Settings` is a page, not a dialog: see
//! `SURFACES`'s own doc below).
//!
//! `focus_ring_contrast_against_each_control_styles_own_fill_reported`
//! (this file's prior revision) is deleted: with the band, the ring
//! never touches a control's own fill, so ring-versus-fill no longer
//! measures anything a user sees. Its last output, run against 0.65
//! (before this task moved `Cargo.lock` to 0.69), is kept in the review
//! package's evidence (`evidence/6.3-ring-vs-fill-deleted-test-0.65-output.txt`),
//! not reproduced here.
use super::THEME_TEST_LOCK;
use crate::*;
use snora::design::contrast::contrast_ratio;

fn as_design_color(c: iced::Color) -> snora::design::Color {
    snora::design::Color::rgba(c.r, c.g, c.b, c.a)
}

/// A surface arama puts a focusable control on, and where its colour is
/// read from - the same place the real UI reads it, named so a reader
/// does not have to trust this file's own arithmetic.
struct Surface {
    name: &'static str,
    color: fn(&iced::Theme, &snora::design::Tokens) -> snora::design::Color,
}

/// Only two surfaces, not three: `NavPage::Settings` is a page now
/// (`app/src/core/view.rs:180`'s `container(..).padding(20)` carries no
/// `.style()` override), not a `SnoraDialog` - it sits on `page` below,
/// already covered there. Only `MediaFocusDialog` and `Confirm` route
/// through `layout.dialog(SnoraDialog::new(elem))`
/// (`app/src/core/view.rs:242`) and so sit on `dialog card`.
const SURFACES: [Surface; 2] = [
    Surface {
        name: "page",
        color: |theme, _tokens| as_design_color(theme.extended_palette().background.base.color),
    },
    Surface {
        name: "dialog card (MediaFocusDialog, Confirm)",
        // The same field snora's own dialog reads for the card's fill:
        // `snora_style::container::card_raised`
        // (snora-style-0.69.0/src/container.rs:95,
        // `background: Some(to_iced_color(tokens.palette.surface_raised)...)`),
        // called by `dialog_card_style`
        // (snora-0.69.0/src/design/render.rs:256-267), which is what
        // `render_dialog`'s `Some(card)` branch
        // (snora-0.69.0/src/overlay/dialog.rs) styles the card
        // `container` with.
        color: |_theme, tokens| tokens.palette.surface_raised,
    },
];

#[test]
fn focus_ring_meets_wcag_1_4_11_against_every_surface_a_control_sits_on() {
    let _guard = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    for preset in ThemePreset::all() {
        set_theme(*preset);
        let theme = iced_theme();
        let t = tokens();
        // T108 (snora 0.77, migration 0.74->0.75 §1): the ring is no
        // longer drawn from `FocusTokens::ring_color` (deprecated,
        // removed in 0.78) - it is drawn from `palette.focus`, held by
        // `Palette::check` at 4.5:1, snora's own guarantee and not
        // arama's floor (this test still asserts only WCAG 1.4.11's
        // 3:1).
        let ring = t.palette.focus;

        for surface in &SURFACES {
            let surface_color = (surface.color)(&theme, &t);
            let ring_vs_surface = contrast_ratio(ring, surface_color);

            eprintln!(
                "=== T101 ring contrast, {preset:?} / {}: ring vs surface = {ring_vs_surface:.2}:1 \
                 (WCAG 1.4.11 floor 3.0) ===",
                surface.name
            );

            assert!(
                ring_vs_surface >= 3.0,
                "{preset:?}: the focus ring contrasts {ring_vs_surface:.2}:1 against the \
                 {} surface, below WCAG 1.4.11's 3:1 floor for non-text UI components - \
                 a surface that fails this is a finding, not something to re-baseline \
                 away (handoff T101 §10)",
                surface.name
            );
        }
    }

    set_theme(ThemePreset::default());
}

/// Extended by handoff T102 §6.5 to every text-scale step, not just
/// every preset: 0.71's `with_text_scale` grows `ring_width` (and
/// shifts `ring_offset` to keep the gap, its own doc comment says) at
/// Large and Larger, so the band must still hold there, not only at
/// `Percent100`.
#[test]
fn focus_ring_keeps_its_band_from_every_control_every_preset() {
    let _guard = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    for preset in ThemePreset::all() {
        for scale in TextScale::all() {
            set_theme(*preset);
            set_text_scale(*scale);
            let t = tokens();

            eprintln!(
                "=== T102 ring band, {preset:?} / {scale:?}: ring_offset={:.1}, \
                 ring_width={:.1} ===",
                t.focus.ring_offset, t.focus.ring_width
            );

            assert!(
                t.focus.ring_offset >= t.focus.ring_width + 2.0,
                "{preset:?} / {scale:?}: ring_offset {:.1} must be at least ring_width {:.1} \
                 + 2.0 - this is the property 0.68 relies on to give the ring exactly one \
                 neighbour, the surface (`FocusTokens::ring_offset`'s own doc, \
                 snora-design-0.74.0/src/focus.rs). A ring without this band touches the \
                 control's own fill, which is what made a focused `primary` button read as \
                 the same button, 2px larger, on 0.65 (1.00:1, this file's own module doc) - \
                 not a property arama's own style functions control (handoff T101 §5, §10; \
                 T102 §6.5 for the text-scale axis): this asserts snora's own token, not \
                 arama's.",
                t.focus.ring_offset,
                t.focus.ring_width
            );
        }
    }

    set_text_scale(TextScale::default());
    set_theme(ThemePreset::default());
}
