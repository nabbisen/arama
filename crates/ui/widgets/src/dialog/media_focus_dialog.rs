use std::path::PathBuf;

use arama_env::cache_lookup_strategy::CacheLookupStrategy;
use arama_sidecar::media::video::video_engine::FfmpegToolchain;
use iced::Task;

use crate::media_preview::{self, Fit, PreviewStore};

#[cfg(test)]
mod draws_without_panicking_on_tiny_skia;
#[cfg(test)]
mod history_focus;
pub mod message;
mod remeasure;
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

/// T110 (handoff §6.4, R9): "each dialog's list (strip, pairs): 64
/// MiB... dropped with the dialog" - this dialog's own strip gets its
/// own store, separate from `preview_store` above (the main image's),
/// so the strip's margin-eviction pressure never competes with the one
/// image the viewer is actually showing right now.
const STRIP_PREVIEW_BUDGET_BYTES: u64 = 64 * 1024 * 1024;

/// T110 (handoff §6.4, R9): the strip's own cell wrapper
/// (`view.rs`: `column![cell, similarity_badge].padding(10)`) adds this
/// much to `MAX_THUMBNAIL_SIZE` along the horizontal scroll axis - read
/// from here by both `view.rs` (the real layout) and
/// `request_strip_previews` (the viewport math), never computed twice
/// (handoff §10).
const STRIP_CELL_HORIZONTAL_PADDING: f32 = 20.0;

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
    /// T110 (handoff §6.4, §6.5, R9): the strip's own preview store -
    /// `view.rs` draws each item's `Preview` with
    /// `media_preview::view::compact` instead of a `Handle::from_path`.
    strip_preview_store: PreviewStore,
    /// T110 (handoff §6.4, R9): the strip's own scrollable viewport, as
    /// of the last real `on_scroll` (`Message::StripScrolled`) - `None`
    /// before the first scroll, same reasoning as the gallery's own
    /// `last_viewport` (`gallery.rs`'s doc comment on that field).
    strip_last_viewport: Option<media_preview::Viewport>,
    /// T110 (handoff §6.1, R9): the window's scale factor, read once
    /// when this dialog opens (`App`'s own `window_scale_factor` at
    /// that moment) and used for every `Fit::Cover { side_px }` this
    /// dialog's own stores (the strip; the main image uses
    /// `Fit::Original` and never needs this) request. **Known gap**,
    /// flagged in this round's review-request package rather than
    /// silently decided: unlike the gallery (which reads `App`'s field
    /// fresh on every `view()` call), a rescale *while this dialog is
    /// already open* does not re-request the strip's cells at a new
    /// physical size - only a fresh scroll or a new strip fetch would,
    /// and by then this field is still the value from when the dialog
    /// opened.
    window_scale_factor: f32,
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
    /// T110 (review 209 round 3, R12/R13): the strip's own scrollable -
    /// previously unidentified, so nothing could ever ask it for its
    /// real on-screen bounds (`remeasure::task`'s own doc comment
    /// explains why that question has to be askable at all).
    pub const STRIP_SCROLLABLE_ID: &'static str = "media-focus-dialog-strip-scrollable";

    pub fn new<T: Into<PathBuf>>(
        path: T,
        cache_lookup_strategy: CacheLookupStrategy,
        similarity_threshold: f32,
        ffmpeg_toolchain: Option<FfmpegToolchain>,
        window_scale_factor: f32,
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
            strip_preview_store: PreviewStore::new(STRIP_PREVIEW_BUDGET_BYTES),
            strip_last_viewport: None,
            window_scale_factor,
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

    /// T110 (handoff §6.4, §6.5, R9): the strip's own "thumbnail, else
    /// original" source for `item` - the same choice `view.rs` used to
    /// make itself when building a `Handle` directly.
    fn strip_decode_path(item: &SimilarMediaItem) -> PathBuf {
        PathBuf::from(item.thumbnail_path.as_deref().unwrap_or(&item.path))
    }

    /// T110 (handoff §6.4, R9): asks `self.strip_preview_store` for
    /// previews of whatever is on screen in the strip right now plus
    /// the margin either side (`self.strip_last_viewport`), and for
    /// the current strip item even if it falls outside that (handoff
    /// §6.4's "a programmatic scroll... counts too" - the same reason
    /// the gallery's own `request_wanted_previews` unions its current
    /// item in). Shared by a real scroll (`Message::StripScrolled`), a
    /// keyboard move (`Message::Move`), a fresh fetch
    /// (`Message::SimilarMediaReady`) and opening a strip item
    /// (`Message::SelectCurrentItem`) - one place this happens, not
    /// four.
    fn request_strip_previews(&mut self) -> Task<Message> {
        if self.similar_media.is_empty() {
            return Task::none();
        }
        let total_items = self.similar_media.len();
        // The strip's own cell extent along its horizontal scroll axis:
        // `MAX_THUMBNAIL_SIZE` plus the `column![cell, badge].padding(10)`
        // wrapper's own left+right padding (`view.rs`) - the one place
        // both this and the real layout read from (handoff §10).
        const CELL_EXTENT: f32 =
            arama_env::MAX_THUMBNAIL_SIZE as f32 + STRIP_CELL_HORIZONTAL_PADDING;

        let (visible_range, wanted_range) = match self.strip_last_viewport {
            Some(viewport) => (
                media_preview::visible_item_range(viewport, CELL_EXTENT, 1, total_items),
                media_preview::wanted_item_range(viewport, CELL_EXTENT, 1, total_items),
            ),
            None => (0..0, 0..0),
        };

        let decode_path_at = |index: usize| Self::strip_decode_path(&self.similar_media[index]);

        let mut visible_paths: Vec<PathBuf> = visible_range.clone().map(decode_path_at).collect();
        let mut margin_paths: Vec<PathBuf> = Vec::new();
        for index in (wanted_range.start..visible_range.start).rev() {
            margin_paths.push(decode_path_at(index));
        }
        for index in visible_range.end..wanted_range.end {
            margin_paths.push(decode_path_at(index));
        }

        if let Some(current) = self
            .current_strip_index
            .map(|index| decode_path_at(index.min(total_items - 1)))
            && !visible_paths.contains(&current)
        {
            visible_paths.push(current);
        }

        let side_px = media_preview::side_px(
            arama_env::MAX_THUMBNAIL_SIZE as u32,
            self.window_scale_factor,
        );
        self.strip_preview_store.sync_wanted(
            &visible_paths,
            &margin_paths,
            Fit::Cover { side_px },
            Message::StripPreviewResult,
        )
    }

    pub fn default_task(&mut self) -> Task<Message> {
        let cloned = self.clone();
        let similar_media_task = Task::perform(
            async move { cloned.similar_media() },
            Message::SimilarMediaReady,
        );
        Task::batch([similar_media_task, self.request_main_image_preview()])
    }

    /// T110 (review 209 round 3, R13): call after anything app-level
    /// that may have changed what the strip should show without this
    /// dialog's own `update` ever running for it - a window resize or
    /// a rescale (`app/src/core/update.rs`'s own handlers for both).
    /// `Message::StripRemeasured`'s handler is what actually asks the
    /// strip's own `PreviewStore` again, once this `Task` resolves.
    pub fn refresh_strip_visible(&self) -> Task<Message> {
        remeasure::task()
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
