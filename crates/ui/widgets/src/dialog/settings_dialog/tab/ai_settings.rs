pub mod message;
mod update;
mod view;

use arama_ai::model::model_container::wav2vec2;
use arama_env::ffmpeg_location::FfmpegLocationPreference;
use arama_sidecar::media::video::video_engine::discovery::FfmpegDiscoveryOutcome;

#[derive(Clone, Debug)]
pub struct AiSettings {
    message: String,
    ffmpeg_state: FfmpegState,
    ffmpeg_preference: FfmpegLocationPreference,
    candidate_failure: Option<(std::path::PathBuf, FfmpegState)>,
    ffmpeg_select_enabled: bool,
    wav2vec2_state: ModelCapabilityState,
    wav2vec2_generation: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FfmpegState {
    #[default]
    Unknown,
    Checking,
    Ready,
    Missing,
    InvalidPair,
    ProbeTimedOut,
    SearchLimited,
    LegacyExcluded,
    InvalidSearchPath,
    FilesystemUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ModelCapabilityState {
    Ready,
    Missing,
    Downloading,
    Errored(String),
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            message: String::new(),
            ffmpeg_state: FfmpegState::Unknown,
            ffmpeg_preference: FfmpegLocationPreference::Auto,
            candidate_failure: None,
            ffmpeg_select_enabled: true,
            wav2vec2_state: if wav2vec2::model().ready().unwrap_or(false) {
                ModelCapabilityState::Ready
            } else {
                ModelCapabilityState::Missing
            },
            wav2vec2_generation: 0,
        }
    }
}

impl AiSettings {
    /// T105 rework (review 206 R3): *Select ffmpeg folder* disables
    /// itself the instant it is pressed (`pick_ffmpeg_directory`,
    /// `app/src/core/update/ffmpeg.rs`), before the native picker it
    /// opens even returns - a replacement at that moment. The
    /// architect decided the successor: back on itself, once the
    /// `update` that re-enables it (`handle_ffmpeg_directory_picked`,
    /// same file) runs with the picker's own result - the fix lives in
    /// that *later*, re-enabling `update`, not in the one that
    /// disables it (handoff §10: never `keeps_focus`/focus a control
    /// that ends this very `update` disabled).
    pub const SELECT_FFMPEG_FOLDER_ID: &'static str = "settings-ai-select-ffmpeg-folder-button";

    pub(crate) fn new(preference: FfmpegLocationPreference) -> Self {
        Self {
            ffmpeg_preference: preference,
            ..Self::default()
        }
    }

    pub(crate) fn should_check_ffmpeg(&self) -> bool {
        self.ffmpeg_state != FfmpegState::Checking
    }

    pub(crate) fn set_ffmpeg_checking(&mut self, preference: FfmpegLocationPreference) {
        self.ffmpeg_preference = preference;
        self.ffmpeg_state = FfmpegState::Checking;
        self.candidate_failure = None;
        self.message = arama_i18n::t("settings.ai.ffmpeg_checking");
    }

    pub(crate) fn set_ffmpeg_outcome(
        &mut self,
        preference: FfmpegLocationPreference,
        outcome: &FfmpegDiscoveryOutcome,
    ) {
        self.ffmpeg_preference = preference;
        self.ffmpeg_state = state_from_outcome(outcome);
        self.candidate_failure = None;
        self.message = if self.ffmpeg_state == FfmpegState::Ready {
            arama_i18n::t("settings.ai.ffmpeg_ready")
        } else {
            String::new()
        };
    }

    pub(crate) fn set_ffmpeg_ready(&mut self, preference: FfmpegLocationPreference, ready: bool) {
        self.ffmpeg_preference = preference;
        self.ffmpeg_state = if ready {
            FfmpegState::Ready
        } else {
            FfmpegState::Missing
        };
        self.candidate_failure = None;
        self.message = if ready {
            arama_i18n::t("settings.ai.ffmpeg_ready")
        } else {
            String::new()
        };
    }

    pub(crate) fn set_ffmpeg_candidate_failure(
        &mut self,
        preference: &FfmpegLocationPreference,
        outcome: &FfmpegDiscoveryOutcome,
    ) {
        let FfmpegLocationPreference::SelectedDirectory(directory) = preference else {
            return;
        };
        self.candidate_failure = Some((directory.clone(), state_from_outcome(outcome)));
    }

    pub(crate) fn set_ffmpeg_candidate_checking(&mut self, preference: &FfmpegLocationPreference) {
        let FfmpegLocationPreference::SelectedDirectory(directory) = preference else {
            return;
        };
        self.candidate_failure = Some((directory.clone(), FfmpegState::Checking));
    }

    pub(crate) fn set_ffmpeg_draining(&mut self, preference: FfmpegLocationPreference) {
        self.ffmpeg_preference = preference;
        self.ffmpeg_state = FfmpegState::Checking;
        self.message = arama_i18n::t("settings.ai.ffmpeg_draining");
    }

    pub(crate) fn set_ffmpeg_select_enabled(&mut self, enabled: bool) {
        self.ffmpeg_select_enabled = enabled;
    }

    /// T108 (review 208 round 4, R3): lets a caller (the `app` crate's
    /// own tests) reach the wav2vec2 *Retry* state - the same reasoning
    /// `SELECT_FFMPEG_FOLDER_ID`'s own doc comment gives for that
    /// re-export - without a real failed download, which this crate has
    /// no deterministic way to produce headlessly. `Missing` (*Get*)
    /// needs no equivalent to reach it: it is already the real default
    /// in a fresh `ARAMA_DATA_HOME`, since no model is ever actually
    /// downloaded there (`AiSettings::default`'s own `wav2vec2::model()
    /// .ready()` check).
    pub(crate) fn set_wav2vec2_errored(&mut self, message: String) {
        self.wav2vec2_state = ModelCapabilityState::Errored(message);
    }

    /// T108 (review 208 round 4, R3): the observable effect of pressing
    /// *Get* or *Retry* (`Message::GetWav2vec2Start`'s own synchronous
    /// state change, before its `Task` resolves) - exposed the same way
    /// for the same reason as `set_ffmpeg_checking` just above, since
    /// `GetWav2vec2Start` itself is not nameable from outside this
    /// crate (`app` has no public path to `ai_settings::message::
    /// Message`).
    pub(crate) fn set_wav2vec2_downloading(&mut self) {
        self.wav2vec2_state = ModelCapabilityState::Downloading;
    }
}

fn state_from_outcome(outcome: &FfmpegDiscoveryOutcome) -> FfmpegState {
    match outcome {
        FfmpegDiscoveryOutcome::Ready { .. } => FfmpegState::Ready,
        FfmpegDiscoveryOutcome::Missing => FfmpegState::Missing,
        FfmpegDiscoveryOutcome::InvalidPair(_) => FfmpegState::InvalidPair,
        FfmpegDiscoveryOutcome::ProbeTimedOut => FfmpegState::ProbeTimedOut,
        FfmpegDiscoveryOutcome::SearchLimitReached(_) => FfmpegState::SearchLimited,
        FfmpegDiscoveryOutcome::LegacyLocationExcluded => FfmpegState::LegacyExcluded,
        FfmpegDiscoveryOutcome::InvalidSearchPath => FfmpegState::InvalidSearchPath,
        FfmpegDiscoveryOutcome::FilesystemUnavailable(_) => FfmpegState::FilesystemUnavailable,
    }
}

#[cfg(test)]
mod control_width_matrix;
#[cfg(test)]
mod focus_after_pressing_a_vanishing_control;
#[cfg(test)]
mod presentation_tests;
