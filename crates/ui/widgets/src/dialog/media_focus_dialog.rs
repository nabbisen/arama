use std::path::PathBuf;

use arama_env::cache_lookup_strategy::CacheLookupStrategy;
use arama_sidecar::media::video::video_engine::FfmpegToolchain;
use iced::Task;

use crate::media_preview::{Fit, PreviewStore};

#[cfg(test)]
mod history_focus;
pub mod message;
mod similar_media;
mod types;
mod update;
mod view;

use message::Message;
use types::SimilarMediaItem;

/// T110 (handoff §6.4): "the media viewer's main image: one entry" -
/// not a real byte cap (`PreviewStore::set_current` already drops
/// every other entry on every move, so only ever one is ever held),
/// but a constant is still given a name and a doc comment rather than
/// a bare `u64::MAX` at the call site, so a reader does not mistake
/// this for an arbitrary number.
const MAIN_IMAGE_PREVIEW_BUDGET_BYTES: u64 = u64::MAX;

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
    /// T087 (RFC 054 §3.5, handoff §6.4): which strip item is current -
    /// the strip's one roving Tab stop. `None` while the strip is empty
    /// (focus stays on Close); `Some(0)` as soon as a non-empty
    /// `similar_media` result arrives.
    current_strip_index: Option<usize>,
    /// T105 rework (review 206 round 4/R10): whether the *next*
    /// `Message::SimilarMediaReady` to arrive should take the strip's
    /// focus (T087 §6.4's own rule - opening the dialog, and opening a
    /// strip item). Recorded here, by whichever `update` arm starts the
    /// fetch, rather than guessed from the result itself - there is
    /// nothing in a `SimilarMediaReady` outcome that distinguishes "this
    /// is the dialog's first lookup" from "this is History ←/→'s own
    /// refetch", so the intent has to travel with the fetch, not be
    /// inferred after the fact. History ←/→ and the cache-lookup select
    /// each already place focus synchronously, in the very same `update`
    /// that starts their own refetch - that placement must not be
    /// overridden once the refetch's result arrives later.
    strip_focus_on_ready: bool,
    /// T110 (handoff §6.4): the main image's own preview store - one
    /// entry, the currently-open history item's. `view.rs` draws its
    /// `Preview` with `media_preview::view::full` instead of building
    /// a `Handle` from `self.history[self.history_index]` itself.
    preview_store: PreviewStore,
}

impl MediaFocusDialog {
    /// T086 (RFC 054 §3.3): Close is this dialog's own focus-on-open target.
    pub const CLOSE_BUTTON_ID: &'static str = "media-focus-dialog-close-button";
    /// T087 (RFC 054 §3.5, handoff §6.4): the strip's one roving Tab stop.
    pub const CURRENT_STRIP_ITEM_ID: &'static str = "media-focus-dialog-current-strip-item";
    /// T105 rework (review 206 R3): the history ← button. Structurally
    /// identical to *Sub dir depth*'s arrows - a clamped, two-ended
    /// range (`0..history.len()`) where each end disables the control
    /// that reached it. ← stays enabled after its own press whenever
    /// the new index is still `> 0` (a disclosure, `view.rs`'s own
    /// `.keeps_focus`); it disables itself exactly when the new index
    /// reaches `0` (a replacement - `update.rs` focuses → instead).
    pub const HISTORY_PREVIOUS_ID: &'static str = "media-focus-dialog-history-previous-button";
    /// T105 rework (review 206 R3): the history → button, the mirror
    /// of [`Self::HISTORY_PREVIOUS_ID`] at the other end of the range.
    pub const HISTORY_NEXT_ID: &'static str = "media-focus-dialog-history-next-button";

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
            current_strip_index: None,
            // The dialog's own first lookup (T087 §6.4) - the strip
            // should take focus once it actually arrives non-empty.
            strip_focus_on_ready: true,
            preview_store: PreviewStore::new(MAIN_IMAGE_PREVIEW_BUDGET_BYTES),
        }
    }

    /// T086: closes whichever of this dialog's own menus is open, on the
    /// engine's single `on_close_menus` channel.
    pub fn close_menus(&mut self) {
        self.cache_lookup_select_open = false;
    }

    /// T110 (handoff §6.4): starts decoding the currently-open history
    /// item's main image, off the UI thread. Called from `new`'s own
    /// caller (`default_task`, below) and again every time the open
    /// path changes (`update.rs`: `SimilarMediaItemDoubleClicked`,
    /// `HistoryPrevious`, `HistoryNext`).
    fn request_main_image_preview(&mut self) -> Task<Message> {
        let path = self.history[self.history_index].clone();
        self.preview_store
            .set_current(path, Fit::Original, Message::PreviewResult)
    }

    pub fn default_task(&mut self) -> Task<Message> {
        let cloned = self.clone();
        let similar_media_task = Task::perform(
            async move { cloned.similar_media() },
            Message::SimilarMediaReady,
        );
        Task::batch([similar_media_task, self.request_main_image_preview()])
    }

    /// T087 (handoff §6.4): the current strip item's path, for Enter to
    /// open - `None` while there is no current item.
    pub fn current_strip_item_path(&self) -> Option<PathBuf> {
        let index = self.current_strip_index?;
        self.similar_media
            .get(index)
            .map(|item| PathBuf::from(item.path.clone()))
    }
}
