pub mod message;
mod update;
mod view;

mod tab;

use arama_env::target_media_type::TargetMediaType;
use arama_env::{TextScale, ThemePreset, ffmpeg_location::FfmpegLocationPreference};
use arama_i18n::Locale;
use tab::{about::About, general_settings::GeneralSettings};
// T086 (handoff §4, from F1's finding in review 192): `Tab` was only
// `use`d into this module, never re-exported, so no test outside this
// crate could select a specific settings tab. A `pub use` keeps `tab`
// itself private (nothing else in it needs to leave the crate).
pub use tab::Tab;
// T086 (RFC 054 §3.3): `app` needs `FileSystemSettings::CACHE_DELETE_BUTTON_ID`
// to return focus there when the Confirm dialog it opens closes.
pub use tab::file_system_settings::FileSystemSettings;
// T100 (RFC 055 §6 Q5): `app` derives this from its own `CacheActivity`
// every frame and hands it down through `SettingsDialog::view`/
// `file_system_cache_delete_enabled`.
pub use tab::file_system_settings::CacheActivityBlocker;
// T105 rework (review 206 R3): `app` needs `AiSettings::
// SELECT_FFMPEG_FOLDER_ID` to focus it again once the picker it opens
// returns (`handle_ffmpeg_directory_picked`) - same reasoning as
// `FileSystemSettings`'s own re-export just above.
pub use tab::ai_settings::AiSettings;

#[derive(Clone, Debug)]
pub struct SettingsDialog {
    tab: Tab,
    general_settings: GeneralSettings,
    ai_settings: AiSettings,
    file_system_settings: FileSystemSettings,
    about: About,
}

impl SettingsDialog {
    pub fn new(
        target_media_type: &TargetMediaType,
        sub_dir_depth_limit: u8,
        similarity_threshold: f32,
        locale: Locale,
        theme: ThemePreset,
        text_scale: TextScale,
        ffmpeg_preference: FfmpegLocationPreference,
    ) -> Self {
        Self {
            tab: Tab::default(),
            general_settings: GeneralSettings::new(
                target_media_type,
                sub_dir_depth_limit,
                similarity_threshold,
                locale,
                theme,
                text_scale,
            ),
            ai_settings: AiSettings::new(ffmpeg_preference),
            file_system_settings: FileSystemSettings::new(),
            about: About::default(),
        }
    }

    /// Review 191: lets a caller (the `app` crate's own tests) confirm
    /// the File system tab's "Cache delete" button really follows a
    /// refresh, without reaching past this crate's own privacy.
    ///
    /// T100: `blocker` is the caller's own `CacheActivity`, derived the
    /// same way `view()` receives it - `None` means `Idle`.
    pub fn file_system_cache_delete_enabled(&self, blocker: Option<CacheActivityBlocker>) -> bool {
        self.file_system_settings.cache_delete_enabled(blocker)
    }

    pub fn set_ffmpeg_checking(&mut self, preference: FfmpegLocationPreference) {
        self.ai_settings.set_ffmpeg_checking(preference);
    }

    pub fn set_ffmpeg_outcome(
        &mut self,
        preference: FfmpegLocationPreference,
        outcome: &arama_sidecar::media::video::video_engine::discovery::FfmpegDiscoveryOutcome,
    ) {
        self.ai_settings.set_ffmpeg_outcome(preference, outcome);
    }

    pub fn set_ffmpeg_ready(&mut self, preference: FfmpegLocationPreference, ready: bool) {
        self.ai_settings.set_ffmpeg_ready(preference, ready);
    }

    pub fn set_ffmpeg_candidate_failure(
        &mut self,
        preference: &FfmpegLocationPreference,
        outcome: &arama_sidecar::media::video::video_engine::discovery::FfmpegDiscoveryOutcome,
    ) {
        self.ai_settings
            .set_ffmpeg_candidate_failure(preference, outcome);
    }

    pub fn set_ffmpeg_candidate_checking(&mut self, preference: &FfmpegLocationPreference) {
        self.ai_settings.set_ffmpeg_candidate_checking(preference);
    }

    pub fn set_ffmpeg_draining(&mut self, preference: FfmpegLocationPreference) {
        self.ai_settings.set_ffmpeg_draining(preference);
    }

    pub fn set_ffmpeg_select_enabled(&mut self, enabled: bool) {
        self.ai_settings.set_ffmpeg_select_enabled(enabled);
    }

    /// T108 (review 208 round 4, R3): see `AiSettings::set_wav2vec2_
    /// errored`'s own doc comment.
    pub fn set_wav2vec2_errored(&mut self, message: String) {
        self.ai_settings.set_wav2vec2_errored(message);
    }

    /// T108 (review 208 round 4, R3): see `AiSettings::set_wav2vec2_
    /// downloading`'s own doc comment.
    pub fn set_wav2vec2_downloading(&mut self) {
        self.ai_settings.set_wav2vec2_downloading();
    }
}
