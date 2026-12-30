use iced::Task;
use iced::widget::operation::focus;

use super::{
    SimilarPairsDialog,
    message::{Message, Move},
};

impl SimilarPairsDialog {
    /// `window_scale_factor`: read fresh by the caller
    /// (`app/src/core/update/component.rs`'s `handle_similar_pairs_
    /// dialog_message`, the one call site) from `App`'s own field,
    /// rather than stored on this dialog - see `visibility`'s own doc
    /// comment for why that used to be a known gap.
    pub fn update(&mut self, message: Message, window_scale_factor: f32) -> Task<Message> {
        match message {
            // The generation has already been checked by the caller
            // (`App::handle_similar_pairs_dialog_message`) before this
            // message reached `update` at all - a stale one never gets
            // here, so there is nothing left to do with it but ignore it.
            Message::EmbeddingsReady(_generation, result) => {
                self.has_read_error = result.outcome.had_errors;
                self.nothing_indexed = result.outcome.nothing_indexed;
                self.ffmpeg_missing_with_videos = result.outcome.ffmpeg_missing_with_videos;
                self.total_found = result.total_found;
                let items = result.outcome.items;
                // T087 (handoff §6.4): "focus starts on the first pair,
                // or on Close while scanning or empty" - the scanning
                // half is already true (Close was focused on open); this
                // is the other half, the moment a non-empty result
                // actually arrives.
                self.current_pair_index = (!items.is_empty()).then_some(0);
                // T110 (handoff §6.4, R9): a fresh result, dropping
                // whatever the previous one held that is not in this
                // one (review 209, R2: no file access here).
                let decode_paths = items.iter().flat_map(SimilarPairsDialog::pair_decode_paths);
                self.preview_store.invalidate_stale(decode_paths);
                self.pairs = Some(items);
                // T110 (review 209 round 4, R18): a fresh scan can drop
                // every pair the previous one held, or hold entirely
                // different ones, with no sensor ever telling
                // `visibility` so (`prune_and_reconcile`'s own doc
                // comment) - prune first, then reconcile with whatever
                // size is still known. Whatever is actually on screen
                // fires its own sensor on the very next redraw
                // regardless, so no separate "fits on screen" trigger
                // is needed here any more.
                let preview_task = self.prune_and_reconcile(window_scale_factor);
                if self.current_pair_index.is_some() {
                    return Task::batch([focus(Self::CURRENT_PAIR_ID), preview_task]);
                }
                return preview_task;
            }
            Message::Progress(compared, total) => self.scan_progress = (compared, total),
            Message::MediaItemEnter(path) => self.hovered_media_item_path_str = Some(path),
            Message::MediaItemDoubleClicked(_) => (),
            Message::MediaExit => self.hovered_media_item_path_str = None,
            // Handled entirely by the caller (`App::handle_similar_pairs_
            // dialog_message`, which intercepts it before this `update`
            // ever runs) - closing the dialog is `App`'s own state, not
            // this struct's.
            Message::CloseClick => (),
            Message::SelectCurrentPair(index) => {
                self.current_pair_index = Some(index);
                // T110 (handoff §6.4, R9): a click only ever sets which
                // pair is current (compatibility §12); the clicked
                // pair's images are, by definition, already on screen,
                // so their own sensors already asked for them - nothing
                // further to request here.
            }
            Message::Move(mv) => {
                if let Some(len) = self.pairs.as_ref().map(Vec::len).filter(|len| *len > 0) {
                    let current = self.current_pair_index.unwrap_or(0);
                    let new_index = match mv {
                        Move::Up => current.saturating_sub(1),
                        Move::Down => (current + 1).min(len - 1),
                    };
                    self.current_pair_index = Some(new_index);
                    // T110 (review 209 round 4, R18): no explicit
                    // preview request here any more - the `focus`
                    // below (snora's `into_view`) scrolls the newly-
                    // current pair into view, and its own sensors fire
                    // on the very next redraw, the same as any other
                    // cell that enters view for any reason.
                    return focus(Self::CURRENT_PAIR_ID);
                }
            }
            // Handled by the caller, the same as `MediaItemDoubleClicked`.
            Message::Activate => (),
            Message::PreviewResult(result) => self.preview_store.apply_result(result),
            Message::CellNear(path) => {
                self.visibility.mark_near(path);
                return self.reconcile(window_scale_factor);
            }
            Message::CellFar(path) => {
                self.visibility.unmark_near(&path);
                return self.reconcile(window_scale_factor);
            }
            Message::CellInView(path, size) => {
                self.visibility.mark_in_view(path, size);
                return self.reconcile(window_scale_factor);
            }
            Message::CellOutOfView(path) => {
                self.visibility.unmark_in_view(&path);
                return self.reconcile(window_scale_factor);
            }
            Message::CellResized(_path, size) => {
                self.visibility.note_resize(size);
                return self.reconcile(window_scale_factor);
            }
            Message::Rescaled => {
                return self.reconcile(window_scale_factor);
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests;
