use std::path::PathBuf;

use arama_env::cache_lookup_strategy::CacheLookupStrategy;
use iced::Size;

use crate::dialog::similarity_read_outcome::SimilarityReadOutcome;
use crate::media_preview::PreviewResult;

use super::types::SimilarMediaItem;

/// T087 (RFC 054 §3.5, handoff §6.4): the strip is a row, so only ← →
/// apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub enum Message {
    SimilarMediaReady(SimilarityReadOutcome<SimilarMediaItem>),
    SimilarMediaItemDoubleClicked(PathBuf),
    HistoryPrevious,
    HistoryNext,
    OpenWithDefault,
    FileManagerShow,
    CacheLookupStrategyChanged(CacheLookupStrategy),
    MediaItemEnter(String),
    MediaItemExit,
    ViewSizeToggle,
    CloseClick,
    /// T086: the cache-lookup-strategy `select`'s own open state.
    CacheLookupSelectOpenChanged(bool),
    /// T087: ← → while the strip's current item holds focus.
    Move(Move),
    /// T087: a single click on a strip item makes it current -
    /// `on_release`, not `on_press` (compatibility §12, same reasoning
    /// as the gallery's `ImageCell`).
    SelectCurrentItem(usize),
    /// T087: Enter (or Space) on the current strip item - opens it, the
    /// same as a double click.
    Activate,
    /// T110 (handoff §6.2, §6.4): the main image's own decode result.
    PreviewResult(PreviewResult),
    /// T110 (handoff §6.2, §6.4, R9): one of the strip's own previews
    /// finished decoding (or turned out unavailable, cancelled, or
    /// unchanged).
    StripPreviewResult(PreviewResult),
    /// T110 (review 209 round 4, R18): the outer sensor's `on_show`/
    /// `on_hide` - a strip cell came within, or left, the one-screen
    /// prefetch margin (`arama_ui_widgets::media_preview::visibility`).
    /// Unlike the gallery's own per-cell messages, these carry no
    /// `window_scale_factor` of their own - `MediaFocusDialog::update`
    /// takes it as its own second parameter instead (one call site,
    /// `app/src/core/update/component.rs`'s `handle_media_focus_dialog_
    /// message`, rather than every history/select/sensor message
    /// needing a copy).
    StripCellNear(PathBuf),
    StripCellFar(PathBuf),
    /// The inner sensor's `on_show`/`on_hide`/`on_resize` - a strip cell
    /// is now strictly on screen (with its real rendered size,
    /// `side_px`'s source), left the screen entirely, or changed size
    /// while still shown.
    StripCellInView(PathBuf, Size),
    StripCellOutOfView(PathBuf),
    StripCellResized(PathBuf, Size),
    /// T110 (review 209 round 4, R18): the window's scale factor
    /// changed with no strip cell's own logical bounds moving at all,
    /// so no sensor fires on its own - `App` dispatches this
    /// explicitly, as an ordinary message like any other (its own
    /// `window_scale_factor` parameter to `update` is what is actually
    /// used to reconcile - this variant carries none of its own).
    Rescaled,
}
