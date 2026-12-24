//! # arama-theme
//!
//! Token-driven styling for arama, backed by the Snora Design system
//! (RFC 010) with a runtime-selectable theme preset (RFC 011).
//!
//! ## Three styling layers
//!
//! A theme switch must move three layers together:
//!
//! * **A — Snora button tokens.** The four button style functions below
//!   ([`primary`], [`ghost`], [`secondary`], [`danger`]) resolve the active
//!   [`snora::design::Tokens`] from the current preset.
//! * **B — Snora container tokens.** Reserved for future card surfaces;
//!   driven by the same [`tokens`].
//! * **C — Base iced theme.** [`iced_theme`] returns an iced [`Theme`]
//!   derived from the active Snora token palette for the application's
//!   `.theme()` callback, so the window background and all stock iced widgets
//!   track the preset as closely as iced's six-role palette allows.
//!
//! ## Global state
//!
//! The active preset is stored in a global `AtomicU8` — the same lock-free
//! pattern arama uses for the i18n locale — so [`set_theme`] and the lookup
//! functions are safe to call from any thread without lifetime friction in
//! `view()`.

use std::sync::atomic::{AtomicU8, Ordering};

use arama_env::{TextScale, ThemePreset};
use iced::{Theme, theme, widget::button};
use snora::design::{Tokens, style::color::to_iced_color};

// ---------------------------------------------------------------------------
// Global preset state
// ---------------------------------------------------------------------------

static THEME_ID: AtomicU8 = AtomicU8::new(0 /* ThemePreset::Light */);

/// Set the active theme preset. Safe to call from any thread.
pub fn set_theme(preset: ThemePreset) {
    THEME_ID.store(preset as u8, Ordering::Relaxed);
}

/// Return the currently active theme preset.
pub fn current_theme() -> ThemePreset {
    match THEME_ID.load(Ordering::Relaxed) {
        1 => ThemePreset::Dark,
        2 => ThemePreset::HighContrastLight,
        3 => ThemePreset::HighContrastDark,
        _ => ThemePreset::Light,
    }
}

static TEXT_SCALE_ID: AtomicU8 = AtomicU8::new(0 /* TextScale::Default */);

/// Set the active text-size scale. Safe to call from any thread, the
/// same lock-free pattern as [`set_theme`] - but unlike theme and
/// locale, **production code must call this at most once, at startup,
/// before `App::settings()` is evaluated** (RFC 052 §2.2). The route
/// 118 of 120 `text(` sites depend on, `iced::Settings.
/// default_text_size`, is read once when the application starts and
/// never again; calling this again afterward would re-scale only the
/// `snora` chrome that reads [`tokens`] on every render, reproducing the
/// half-scaled interface RFC 052 §1 measured and rejected. The settings
/// dialog's own change handler persists a new choice to `settings.json`
/// and shows a restart notice - it must never call this function.
///
/// Mutable (not a one-shot `OnceLock`) because the headless layout
/// matrix (RFC 053 §2.1) needs to exercise all three steps within one
/// test binary; production's own single-call discipline is enforced by
/// review, the same way nothing but the theme-change handler calls
/// [`set_theme`].
pub fn set_text_scale(scale: TextScale) {
    TEXT_SCALE_ID.store(scale as u8, Ordering::Relaxed);
}

/// Return the currently active text-size scale.
pub fn current_text_scale() -> TextScale {
    match TEXT_SCALE_ID.load(Ordering::Relaxed) {
        1 => TextScale::Large,
        2 => TextScale::Larger,
        _ => TextScale::Default,
    }
}

// ---------------------------------------------------------------------------
// Preset → tokens (layers A / B) and → iced Theme (layer C)
// ---------------------------------------------------------------------------

/// The Snora Design tokens for the active preset.
///
/// Returns an owned `Tokens`; snora's style helpers clone tokens into their
/// style closures anyway, so this avoids any `'static` lifetime constraint.
/// `Tokens` is small and `Clone`; the per-button clone cost in `view()` is
/// negligible.
///
/// RFC 052 §2.1 / handoff T102 §6.5 (snora 0.71, 0.74): scales by
/// [`current_text_scale`] before returning, through snora's own
/// [`Tokens::with_text_scale`] rather than arama's former
/// `scale_typography` (which scaled `Typography` alone) - this is the
/// one place that matters, since every typography accessor below
/// (`body_size`, `label_size`, ...) and `App::settings()`'s own
/// `default_text_size` all read `tokens()` rather than
/// `tokens_for_preset()` directly. `with_text_scale` scales every text
/// role, every target floor, every icon and the focus ring's own width
/// together - spacing and the grid's geometry do not follow it
/// (snora's design guide, "What follows the scale"; T097's grid is
/// unaffected). `iced_theme()` below calls `tokens_for_preset()`
/// instead, deliberately unscaled: it only ever reads `tokens.palette`
/// (colour), never `typography`, so scaling it there would be dead
/// code, not a second place this needs doing.
pub fn tokens() -> Tokens {
    tokens_for_preset(current_theme()).with_text_scale(text_scale_step(current_text_scale()))
}

/// arama's three steps (RFC 052 §2), mapped onto snora's five
/// (handoff T102 §6.5, owner-authorized 2026-12-15) - no new step is
/// added on either side.
fn text_scale_step(scale: TextScale) -> snora::design::TextScale {
    match scale {
        TextScale::Default => snora::design::TextScale::Percent100,
        TextScale::Large => snora::design::TextScale::Percent125,
        TextScale::Larger => snora::design::TextScale::Percent150,
    }
}

fn tokens_for_preset(preset: ThemePreset) -> Tokens {
    match preset {
        ThemePreset::Light => Tokens::light(),
        ThemePreset::Dark => Tokens::dark(),
        ThemePreset::HighContrastLight => Tokens::high_contrast_light(),
        ThemePreset::HighContrastDark => Tokens::high_contrast_dark(),
    }
}

/// The writing direction every `snora::design::control` and `AppLayout`
/// in arama is built with (0.74, RFC-151 requires one as `control`'s
/// required last argument; handoff T102 §6.2).
///
/// Always [`snora::LayoutDirection::Ltr`]: both of arama's languages
/// (English, Japanese) are written left to right. A right-to-left
/// language (Arabic, Hebrew, Persian) is the one thing that changes
/// this function - and only this function: every call site reads it
/// from here rather than writing `LayoutDirection::Ltr` by hand, so the
/// layout and its controls can never disagree about direction.
pub fn direction() -> snora::LayoutDirection {
    snora::LayoutDirection::Ltr
}

/// Scales a hand-set icon size or control padding by the active text
/// scale (0.73 §4, handoff T102 §6.5): `Tokens::with_text_scale` grows
/// every text role, every target floor, icons and the focus ring it
/// owns, but **a size or padding set by hand does not follow it** -
/// snora's own design guide names exactly this case and gives exactly
/// this fix: "multiply it by `tokens.text_scale().factor()`". Called at
/// every `.size(..)` arama sets on an icon that sits inside a
/// `snora::design::control`, and every `.padding(..)` arama sets on a
/// control itself, so that control's target still grows with its text
/// at Large/Larger (WCAG 2.5.8) - one helper, not one multiplication
/// written out at each site.
///
/// Spacing between controls and the grid's own geometry are
/// deliberately **not** run through this: snora's own spacing tokens do
/// not follow the scale either (snora's design guide, "What follows the
/// scale"), and the grid's geometry is T097's to change.
pub fn scaled(value: f32) -> f32 {
    value * tokens().text_scale().factor()
}

/// The base iced [`Theme`] for the active preset (layer C).
///
/// Snora exposes 18 semantic palette roles, while iced 0.14's custom theme
/// palette accepts six core roles. This bridge maps the six roles that survive
/// cleanly so stock iced widgets receive the active preset's high-contrast
/// colors instead of falling back to the built-in light/dark palettes.
pub fn iced_theme() -> Theme {
    let preset = current_theme();
    let tokens = tokens_for_preset(preset);

    Theme::custom(theme_name(preset), iced_palette_from_tokens(&tokens))
}

fn iced_palette_from_tokens(tokens: &Tokens) -> theme::Palette {
    let palette = &tokens.palette;

    theme::Palette {
        background: to_iced_color(palette.surface),
        text: to_iced_color(palette.text_primary),
        primary: to_iced_color(palette.accent),
        success: to_iced_color(palette.success),
        warning: to_iced_color(palette.warning),
        danger: to_iced_color(palette.danger),
    }
}

fn theme_name(preset: ThemePreset) -> &'static str {
    match preset {
        ThemePreset::Light => "arama-light",
        ThemePreset::Dark => "arama-dark",
        ThemePreset::HighContrastLight => "arama-high-contrast-light",
        ThemePreset::HighContrastDark => "arama-high-contrast-dark",
    }
}

// ---------------------------------------------------------------------------
// Button style functions (layer A) — drop-in shape for iced's `.style(...)`
// ---------------------------------------------------------------------------

/// Primary (accent) button style — active navigation item, confirmations.
pub fn primary(_theme: &Theme, status: button::Status) -> button::Style {
    snora::design::style::button::primary(&tokens(), status)
}

/// Ghost (transparent) button style — token-driven equivalent of iced's
/// `button::text`, used for inactive navigation items.
pub fn ghost(_theme: &Theme, status: button::Status) -> button::Style {
    snora::design::style::button::ghost(&tokens(), status)
}

/// Secondary button style — non-primary actions such as "Skip".
pub fn secondary(_theme: &Theme, status: button::Status) -> button::Style {
    snora::design::style::button::secondary(&tokens(), status)
}

/// Danger button style — destructive actions such as "Stop".
pub fn danger(_theme: &Theme, status: button::Status) -> button::Style {
    snora::design::style::button::danger(&tokens(), status)
}

// ---------------------------------------------------------------------------
// Text role functions (RFC 043) — the six-role type scale, resolved against
// the active preset with no argument, same shape as the button functions
// above. Kept here rather than importing `snora` into every UI crate that
// wants a role: this is the only crate the workspace wires to `snora`
// directly (besides `app`), so this is the seam.
// ---------------------------------------------------------------------------

use iced::{Pixels, widget::text::LineHeight};

/// `body` text size — ordinary explanatory text.
pub fn body_size() -> Pixels {
    snora::design::style::text::body_size(&tokens())
}

/// `body` line height.
pub fn body_line_height() -> LineHeight {
    snora::design::style::text::body_line_height(&tokens())
}

/// `body_small` text size — secondary metadata, compact help.
pub fn body_small_size() -> Pixels {
    snora::design::style::text::body_small_size(&tokens())
}

/// `body_small` line height.
pub fn body_small_line_height() -> LineHeight {
    snora::design::style::text::body_small_line_height(&tokens())
}

/// `label` text size — button, field and chip labels.
pub fn label_size() -> Pixels {
    snora::design::style::text::label_size(&tokens())
}

/// `label` line height.
pub fn label_line_height() -> LineHeight {
    snora::design::style::text::label_line_height(&tokens())
}

/// `title` text size — card / dialog / notice title.
pub fn title_size() -> Pixels {
    snora::design::style::text::title_size(&tokens())
}

/// `title` line height.
pub fn title_line_height() -> LineHeight {
    snora::design::style::text::title_line_height(&tokens())
}

/// `heading` text size — page or section heading.
pub fn heading_size() -> Pixels {
    snora::design::style::text::heading_size(&tokens())
}

/// `heading` line height.
pub fn heading_line_height() -> LineHeight {
    snora::design::style::text::heading_line_height(&tokens())
}

/// `display` text size — rare major page title.
pub fn display_size() -> Pixels {
    snora::design::style::text::display_size(&tokens())
}

/// `display` line height.
pub fn display_line_height() -> LineHeight {
    snora::design::style::text::display_line_height(&tokens())
}

#[cfg(test)]
mod tests;
