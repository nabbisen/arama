use std::path::PathBuf;

use arama_env::cache_lookup_strategy::CacheLookupStrategy;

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
    /// T110 (handoff §6.4, R9): the strip's scrollable reported a new
    /// viewport - built in `view.rs`'s own `on_scroll`.
    StripScrolled(iced::widget::scrollable::Viewport),
    /// T110 (handoff §6.2, §6.4, R9): one of the strip's own previews
    /// finished decoding (or turned out unavailable, cancelled, or
    /// unchanged).
    StripPreviewResult(PreviewResult),
}
