use arama_env::target_media_type::TargetMediaType;
use arama_env::{TextScale, ThemePreset};
use arama_i18n::Locale;

use super::{
    Tab,
    tab::{about, ai_settings, file_system_settings, general_settings},
};

#[derive(Debug, Clone)]
pub enum Message {
    TargetMediaTypeChanged(TargetMediaType),
    SubDirDepthLimitChanged(u8),
    SimilarityThresholdChanged(f32),
    LocaleChanged(Locale),
    ThemeChanged(ThemePreset),
    TextScaleChanged(TextScale),
    RefreshAiCapabilities,
    FfmpegRecheckRequested,
    FfmpegSelectRequested,
    FfmpegClearRequested,
    /// Task 039: bubbled up so the app can open the confirmation dialog -
    /// the tab itself never deletes anything.
    CacheDeleteRequested,
    /// T089 (RFC 048 §4): the app sends this once a cache delete actually
    /// completes (`app/src/core/update/cache.rs`'s
    /// `handle_cache_delete_finished`) - the File system tab's disk-space
    /// figure and "Cache delete" enablement are state now, refreshed here
    /// rather than recomputed every redraw.
    RefreshFileSystemInfo,
    TabSelect(Tab),
    GeneralSettingsTabMessage(general_settings::message::Message),
    AiSettingsTabMessage(ai_settings::message::Message),
    FileSystemSettingsTabMessage(file_system_settings::message::Message),
    AboutTabMessage(about::message::Message),
}
