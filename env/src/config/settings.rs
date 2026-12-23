use arama_i18n::Locale;
use serde::{Deserialize, Serialize};

pub mod cache_lookup_strategy;
pub mod ffmpeg_location;
pub mod target_media_type;

use crate::{DEFAULT_THUMBNAIL_SIZE, MIN_IMAGE_SIMILARITY};
use cache_lookup_strategy::CacheLookupStrategy;
use ffmpeg_location::FfmpegLocationPreference;
use target_media_type::TargetMediaType;

/// User-selectable application theme preset. Maps to the four Snora Design
/// token presets (and, for the base iced theme, to `Theme::Light` / `Dark`).
/// Pure data — no GUI dependency, so it lives in `arama-env` alongside the
/// other persisted setting enums. The token / iced-`Theme` mapping lives in
/// `arama-theme`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreset {
    #[default]
    Light,
    Dark,
    HighContrastLight,
    HighContrastDark,
}

impl ThemePreset {
    /// All presets in display order.
    pub fn all() -> &'static [ThemePreset] {
        &[
            ThemePreset::Light,
            ThemePreset::Dark,
            ThemePreset::HighContrastLight,
            ThemePreset::HighContrastDark,
        ]
    }
}

/// User-selectable text size (RFC 052 §2). Three steps, mapped by
/// `arama-theme` onto snora's own five (`snora::design::TextScale`,
/// handoff T102 §6.5) and applied once, at startup, through
/// `Tokens::with_text_scale` - not a runtime-switchable global like
/// [`ThemePreset`], since `iced::Settings.default_text_size` (the route
/// 118 of 120 `text(` sites depend on) is read once when the
/// application starts and never again (RFC 043 §3.1). Pure data, same
/// reasoning as `ThemePreset` above: no GUI dependency, so it lives in
/// `arama-env`; the scaling itself lives in `arama-theme`, which reads
/// these three variants and nothing else of this type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextScale {
    #[default]
    Default,
    Large,
    Larger,
}

impl TextScale {
    /// All steps in display order.
    pub fn all() -> &'static [TextScale] {
        &[TextScale::Default, TextScale::Large, TextScale::Larger]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub root_dir_path: String,
    pub target_media_type: TargetMediaType,
    pub sub_dir_depth_limit: u8,
    pub thumbnail_size: u16,
    pub cache_lookup_strategy: CacheLookupStrategy,
    /// Cosine-similarity threshold for the focus view and similarity pairs
    /// finder. Defaults to [`MIN_IMAGE_SIMILARITY`] (0.86).
    /// `serde(default)` ensures existing settings files load cleanly.
    #[serde(default = "default_similarity_threshold")]
    pub similarity_threshold: f32,
    #[serde(default)]
    pub locale: Locale,
    #[serde(default)]
    pub theme: ThemePreset,
    #[serde(default)]
    pub text_scale: TextScale,
    #[serde(default)]
    pub ffmpeg_location: FfmpegLocationPreference,
}

fn default_similarity_threshold() -> f32 {
    MIN_IMAGE_SIMILARITY
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            root_dir_path: String::default(),
            target_media_type: TargetMediaType::default(),
            sub_dir_depth_limit: 0,
            thumbnail_size: DEFAULT_THUMBNAIL_SIZE,
            cache_lookup_strategy: CacheLookupStrategy::default(),
            similarity_threshold: default_similarity_threshold(),
            locale: Locale::default(),
            theme: ThemePreset::default(),
            text_scale: TextScale::default(),
            ffmpeg_location: FfmpegLocationPreference::default(),
        }
    }
}

#[cfg(test)]
mod tests;
