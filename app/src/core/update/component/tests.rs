use arama_ui_main::{
    components::setup::downloader::{
        message as downloader_message,
        state::{DownloadBytes, DownloadProgress},
    },
    views::setup::message::Message as SetupMessage,
};

use super::setup_message_refreshes_ai;

#[test]
fn model_progress_refreshes_persistent_ai_settings_state() {
    let message =
        SetupMessage::DownloaderMessage(downloader_message::Message::AiModelProgressUpdated(
            1,
            DownloadProgress::Downloading(DownloadBytes {
                downloaded: 50,
                total: Some(100),
            }),
        ));

    assert!(setup_message_refreshes_ai(&message));
    assert!(!setup_message_refreshes_ai(&SetupMessage::Skip));
}
