use arama_env::target_media_type::TargetMediaType;
use arama_env::{TextScale, ThemePreset};
use arama_i18n::Locale;

pub mod message;
#[cfg(test)]
mod tests;
mod update;
mod view;

#[derive(Clone, Debug)]
pub struct GeneralSettings {
    target_media_type: TargetMediaType,
    sub_dir_depth_limit: u8,
    similarity_threshold: f32,
    locale: Locale,
    theme: ThemePreset,
    text_scale: TextScale,
}

impl GeneralSettings {
    /// T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`, handoff
    /// §6.2-§6.3): *Sub dir depth*'s two arrows, range 0-2. ↑ at depth 0
    /// stays enabled after it is pressed (depth becomes 1, still < 2) -
    /// a disclosure, declared `.keeps_focus` in `view.rs` only at that
    /// depth. ↑ at depth 1 disables itself (depth becomes 2) - a
    /// replacement; `update.rs` focuses `SUB_DIR_DEPTH_DECREASE_ID`
    /// instead, explicitly, in the same `update`. Symmetric for ↓: it
    /// stays enabled at depth 2 (a disclosure for ↓), and disables
    /// itself at depth 1 going to 0 (a replacement; `update.rs` focuses
    /// `SUB_DIR_DEPTH_INCREASE_ID`).
    pub const SUB_DIR_DEPTH_INCREASE_ID: &'static str =
        "settings-general-sub-dir-depth-increase-button";
    pub const SUB_DIR_DEPTH_DECREASE_ID: &'static str =
        "settings-general-sub-dir-depth-decrease-button";
    /// T105 rework (review 206 R4): the one place *Sub dir depth*'s
    /// upper limit is written - `view.rs`'s own enablement/`keeps_focus`
    /// conditions and `update.rs`'s own disabling-transition match arm
    /// both read this constant now, rather than each writing the
    /// literal `2` on its own (they could silently disagree if the
    /// range ever changed). The lower limit (`0`) is not duplicated
    /// anywhere - only the upper one was written twice.
    pub const SUB_DIR_DEPTH_MAX: u8 = 2;

    pub fn new(
        target_media_type: &TargetMediaType,
        sub_dir_depth_limit: u8,
        similarity_threshold: f32,
        locale: Locale,
        theme: ThemePreset,
        text_scale: TextScale,
    ) -> Self {
        Self {
            target_media_type: target_media_type.to_owned(),
            sub_dir_depth_limit,
            similarity_threshold,
            locale,
            theme,
            text_scale,
        }
    }
}
