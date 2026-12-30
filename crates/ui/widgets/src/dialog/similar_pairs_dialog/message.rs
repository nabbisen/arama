use crate::media_preview::PreviewResult;

use super::types::EmbeddingsReadyResult;

/// T087 (RFC 054 §3.5, handoff §6.4): the list has no columns, so only
/// the two ends of the arrow set apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Review 162 (T061's second rework): the `u64` is the generation
    /// `default_task` was started with - the same value `App` had just
    /// incremented and stored at the moment this scan began. A dialog
    /// close-then-reopen starts a new scan with a new generation while
    /// the old one, unable to be aborted (`ScanControl`'s own doc
    /// comment explains why), is still running; without this, its
    /// eventual partial result would be accepted as if it were the new
    /// scan's, overwriting the new scan's own in-progress state and
    /// dropping its control. The caller (`App`) compares this against
    /// its current generation and drops anything that does not match,
    /// before this message ever reaches `update` below.
    EmbeddingsReady(u64, EmbeddingsReadyResult),
    /// RFC 047 S6 / review 161 #3: `(compared, total)`, read from the
    /// scan's own `ScanControl` on a timer while it runs. Delivered only
    /// while `pairs` is still `None` - once `EmbeddingsReady` arrives a
    /// late tick is possible but harmless, `update` simply has nothing
    /// left to do with it.
    Progress(usize, usize),
    MediaItemEnter(String),
    MediaItemDoubleClicked(String),
    MediaExit,
    /// T086 (RFC 054 §3.3): until now this dialog closed only through
    /// Escape or a backdrop click (`app`'s own `on_close_modals`), with
    /// nothing in its own view for the keyboard to reach - the inventory
    /// test (§6.6) found it had no Tab stop at all. A real Close control
    /// needed one, so this names a dialog-local reason to close, same as
    /// `media_focus_dialog`'s own `CloseClick`.
    CloseClick,
    /// T087 (RFC 054 §3.5, handoff §6.4): ↑ ↓ while the current pair's
    /// control holds focus.
    Move(Move),
    /// T087: a single click on either image of a pair makes that pair
    /// current - `on_release`, not `on_press`, so it answers the click
    /// without changing what a double click already does (compatibility
    /// §12).
    SelectCurrentPair(usize),
    /// T087: Enter (or Space) on the current pair's control - opens its
    /// left item, the same as a double click on the left image. Handled
    /// by the caller (`App::handle_similar_pairs_dialog_message`), the
    /// same as `MediaItemDoubleClicked` - never a copy of what it does.
    Activate,
    /// T110 (handoff §6.4, R9): the list's scrollable reported a new
    /// viewport - built in `view.rs`'s own `on_scroll`.
    Scrolled(iced::widget::scrollable::Viewport),
    /// T110 (handoff §6.2, §6.4, R9): one of the list's own previews
    /// finished decoding (or turned out unavailable, cancelled, or
    /// unchanged).
    PreviewResult(PreviewResult),
}
