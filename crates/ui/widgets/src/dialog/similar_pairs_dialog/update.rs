use iced::Task;
use iced::widget::operation::focus;

use super::{
    SimilarPairsDialog,
    message::{Message, Move},
    remeasure,
};

impl SimilarPairsDialog {
    pub fn update(&mut self, message: Message) -> Task<Message> {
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
                let preview_task = self.request_pair_previews();
                // T110 (review 209 round 3, R12/R13): a fresh scan is
                // this dialog's own "map rebuild" trigger - `preview_
                // task` above already asks again using whatever
                // `last_viewport` happens to be cached (right away, no
                // round trip needed), but a list that fits on screen
                // may never have had a real `Scrolled` at all (same
                // root cause `remeasure`'s own doc comment explains) -
                // `remeasure::task()` is what actually measures the
                // real tree and corrects that, shortly after this same
                // frame.
                let remeasure_task = remeasure::task();
                if self.current_pair_index.is_some() {
                    return Task::batch([
                        focus(Self::CURRENT_PAIR_ID),
                        preview_task,
                        remeasure_task,
                    ]);
                }
                return Task::batch([preview_task, remeasure_task]);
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
                return self.request_pair_previews();
            }
            Message::Move(mv) => {
                if let Some(len) = self.pairs.as_ref().map(Vec::len).filter(|len| *len > 0) {
                    let current = self.current_pair_index.unwrap_or(0);
                    let new_index = match mv {
                        Move::Up => current.saturating_sub(1),
                        Move::Down => (current + 1).min(len - 1),
                    };
                    self.current_pair_index = Some(new_index);
                    // T110 (handoff §6.4, R9): a programmatic scroll
                    // (snora's `into_view`, following this `focus`)
                    // does not fire `on_scroll` - `request_pair_
                    // previews`'s own union of `self.current_pair_
                    // index` is what asks for this pair's previews
                    // regardless.
                    let preview_task = self.request_pair_previews();
                    return Task::batch([focus(Self::CURRENT_PAIR_ID), preview_task]);
                }
            }
            // Handled by the caller, the same as `MediaItemDoubleClicked`.
            Message::Activate => (),
            Message::Scrolled(viewport) => {
                self.last_viewport = Some(crate::media_preview::Viewport {
                    scroll_offset: viewport.absolute_offset().y,
                    viewport_extent: viewport.bounds().height,
                });
                return self.request_pair_previews();
            }
            Message::PreviewResult(result) => self.preview_store.apply_result(result),
            // T110 (review 209 round 3, R12/R13): a real measurement of
            // this list's own scrollable - see `remeasure`'s own doc
            // comment and `request_pair_previews` on why this is the
            // path that actually fixes R12, not merely a duplicate of
            // what `Scrolled` already does.
            Message::Remeasured(measured) => {
                if !measured.found {
                    return Task::none();
                }
                self.last_viewport = Some(crate::media_preview::Viewport {
                    scroll_offset: measured.scroll_offset,
                    viewport_extent: measured.viewport_extent,
                });
                return self.request_pair_previews();
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests;
