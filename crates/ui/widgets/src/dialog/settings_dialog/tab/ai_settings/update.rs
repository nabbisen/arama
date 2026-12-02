use arama_ai::model::model_container::{ModelDownloadStatus, clip, wav2vec2};
use arama_i18n::t;
use iced::Task;

use super::{AiSettings, message::Message};

fn wav2vec2_state(status: ModelDownloadStatus) -> super::ModelCapabilityState {
    match status {
        ModelDownloadStatus::Ready => super::ModelCapabilityState::Ready,
        ModelDownloadStatus::Downloading => super::ModelCapabilityState::Downloading,
        ModelDownloadStatus::Failed => {
            super::ModelCapabilityState::Errored(t("settings.ai.wav2vec2_error"))
        }
        ModelDownloadStatus::Idle => super::ModelCapabilityState::Missing,
    }
}

impl AiSettings {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::LoadStart => {
                self.message = t("settings.ai.clip_loading");

                Task::perform(
                    async {
                        match clip::model().download().await {
                            Ok(_) => None,
                            Err(err) => Some(err.to_string()),
                        }
                    },
                    Message::Loaded,
                )
            }
            Message::Loaded(result) => {
                if let Some(err) = result {
                    self.message = err;
                }
                Task::none()
            }
            Message::RefreshCapabilities => {
                self.wav2vec2_state = wav2vec2_state(wav2vec2::model().download_status());
                Task::none()
            }
            Message::GetWav2vec2Start => {
                if self.wav2vec2_state == super::ModelCapabilityState::Downloading
                    || wav2vec2::model().download_status() == ModelDownloadStatus::Downloading
                {
                    self.wav2vec2_state = super::ModelCapabilityState::Downloading;
                    return Task::none();
                }
                self.wav2vec2_generation = self.wav2vec2_generation.saturating_add(1);
                let generation = self.wav2vec2_generation;
                self.wav2vec2_state = super::ModelCapabilityState::Downloading;
                Task::perform(
                    async {
                        wav2vec2::model()
                            .download()
                            .await
                            .map_err(|error| error.to_string())
                    },
                    move |result| Message::Wav2vec2Got(generation, result),
                )
            }
            Message::Wav2vec2Got(generation, result) => {
                if generation != self.wav2vec2_generation {
                    return Task::none();
                }
                self.wav2vec2_state = match result {
                    Ok(()) => super::ModelCapabilityState::Ready,
                    Err(error) => super::ModelCapabilityState::Errored(error),
                };
                Task::none()
            }
            Message::CheckFfmpeg => {
                if self.ffmpeg_state == super::FfmpegState::Checking {
                    return Task::none();
                }
                self.ffmpeg_state = super::FfmpegState::Checking;
                self.message = t("settings.ai.ffmpeg_checking");
                Task::done(Message::FfmpegRecheckRequested)
            }
            Message::FfmpegRecheckRequested
            | Message::SelectFfmpegDirectory
            | Message::ClearFfmpegSelection => Task::none(),
        }
    }
}

#[cfg(test)]
mod tests;
