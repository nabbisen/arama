use std::path::PathBuf;

use arama_env::cache_lookup_strategy::CacheLookupStrategy;
use arama_sidecar::media::video::video_engine::FfmpegToolchain;
use iced::Task;

pub mod message;
mod similar_media;
mod types;
mod update;
mod view;

use message::Message;
use types::SimilarMediaItem;

#[derive(Clone, Debug)]
pub struct MediaFocusDialog {
    history: Vec<PathBuf>,
    history_index: usize,
    hovered_media_item_path_str: Option<String>,
    actual_size: bool,
    cache_lookup_strategy: CacheLookupStrategy,
    similarity_threshold: f32,
    similar_media: Vec<SimilarMediaItem>,
    /// Set when any cache read failed while preparing `similar_media`
    /// (RFC 035). One aggregated flag per lookup, not one per failed file.
    has_read_error: bool,
    /// RFC 036: distinguishes "nothing indexed yet" from "searched and
    /// found nothing" when `similar_media` is empty and there was no
    /// read error.
    nothing_indexed: bool,
    /// RFC 036: true when the focused item is a video and no
    /// ffmpeg/ffprobe pair was found, so video comparison did not run.
    ffmpeg_missing_with_videos: bool,
    ffmpeg_toolchain: Option<FfmpegToolchain>,
    /// T086 (RFC 054 §3.2): the cache-lookup-strategy `select`'s own open
    /// state, closed through the engine's single `on_close_menus` message
    /// (snora's form module docs) rather than a second channel.
    cache_lookup_select_open: bool,
}

impl MediaFocusDialog {
    /// T086 (RFC 054 §3.3): Close is this dialog's own focus-on-open target.
    pub const CLOSE_BUTTON_ID: &'static str = "media-focus-dialog-close-button";

    pub fn new<T: Into<PathBuf>>(
        path: T,
        cache_lookup_strategy: CacheLookupStrategy,
        similarity_threshold: f32,
        ffmpeg_toolchain: Option<FfmpegToolchain>,
    ) -> Self {
        Self {
            history: vec![path.into()],
            history_index: 0,
            hovered_media_item_path_str: None,
            actual_size: false,
            cache_lookup_strategy,
            similarity_threshold,
            similar_media: vec![],
            has_read_error: false,
            nothing_indexed: false,
            ffmpeg_missing_with_videos: false,
            ffmpeg_toolchain,
            cache_lookup_select_open: false,
        }
    }

    /// T086: closes whichever of this dialog's own menus is open, on the
    /// engine's single `on_close_menus` channel.
    pub fn close_menus(&mut self) {
        self.cache_lookup_select_open = false;
    }

    pub fn default_task(&self) -> Task<Message> {
        let cloned = self.clone();
        Task::perform(
            async move { cloned.similar_media() },
            Message::SimilarMediaReady,
        )
    }
}
