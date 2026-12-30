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
    /// T110 (review 209 round 3, R12/R13): a real measurement of the
    /// strip's own scrollable - what fixes R12 (a strip short enough to
    /// fit on screen never fires a real `StripScrolled` at all, the
    /// same root cause the gallery's own `Measured`'s doc comment
    /// explains) and what every R13 trigger (a fresh fetch, a window
    /// resize, a rescale) asks for instead of trusting a
    /// `strip_last_viewport` that trigger may itself have made stale.
    StripRemeasured(StripMeasured),
}

/// T110 (review 209 round 3, R12): a real measurement of the strip's
/// own scrollable (`MediaFocusDialog::STRIP_SCROLLABLE_ID`), along its
/// horizontal scroll axis - the strip's counterpart to the gallery's
/// `gallery::message::Measured`, without a grid-width sensor (the strip
/// is a single row, not a wrapping grid, so it has no equivalent to
/// measure).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripMeasured {
    pub scroll_offset: f32,
    pub viewport_extent: f32,
    pub found: bool,
}
