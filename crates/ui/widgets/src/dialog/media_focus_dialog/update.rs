use iced::Task;
use iced::widget::operation::focus;

use super::MediaFocusDialog;
use super::message::{Message, Move};
use super::remeasure;

impl MediaFocusDialog {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SimilarMediaReady(outcome) => {
                self.has_read_error = outcome.had_errors;
                self.nothing_indexed = outcome.nothing_indexed;
                self.ffmpeg_missing_with_videos = outcome.ffmpeg_missing_with_videos;
                self.similar_media = outcome.items;
                // T087 (handoff §6.4): "focus starts on the current item
                // [of the strip], or on Close if the strip is empty" -
                // the empty half is already true (Close was focused on
                // open); this is the moment a non-empty strip actually
                // arrives (here, and after every re-fetch below).
                self.current_strip_index = (!self.similar_media.is_empty()).then_some(0);
                // T105 rework (review 206 round 4/R10): only take the
                // strip's focus if the fetch that produced this result
                // asked for it (the dialog's own first lookup, or
                // opening a strip item) - see `strip_focus_on_ready`'s
                // own doc comment. History ←/→ and the cache-lookup
                // select already place focus synchronously, in the same
                // `update` that starts their own refetch; this must not
                // override that once their refetch's result arrives.
                // T110 (handoff §6.4, R9): a fresh strip, dropping
                // whatever the previous one held that is not in this
                // one (review 209, R2: no file access here - the
                // actual decode happens in `request_strip_previews`'s
                // own `sync_wanted` call, for whichever of these paths
                // is not already fresh).
                let strip_paths = self.similar_media.iter().map(Self::strip_decode_path);
                self.strip_preview_store.invalidate_stale(strip_paths);
                let preview_task = self.request_strip_previews();
                // T110 (review 209 round 3, R12/R13): a fresh strip is
                // this dialog's own "map rebuild" trigger - `preview_
                // task` above already asks again using whatever
                // `strip_last_viewport` happens to be cached (right
                // away, no round trip needed), but a strip that fits
                // on screen may never have had a real `StripScrolled`
                // at all (same root cause `remeasure`'s own doc
                // comment explains for the gallery) - `remeasure::
                // task()` is what actually measures the real tree and
                // corrects that, shortly after this same frame.
                let remeasure_task = remeasure::task();

                if self.current_strip_index.is_some() && self.strip_focus_on_ready {
                    return Task::batch([
                        focus(Self::CURRENT_STRIP_ITEM_ID),
                        preview_task,
                        remeasure_task,
                    ]);
                }
                return Task::batch([preview_task, remeasure_task]);
            }
            Message::SimilarMediaItemDoubleClicked(path) => {
                self.history.push(path.clone());
                self.history_index = self.history.len() - 1;
                self.hovered_media_item_path_str = None;
                self.similar_media = vec![];
                // T087 §6.4: opening a strip item is one of the two
                // cases whose refetch should take the strip's focus
                // once it arrives.
                self.strip_focus_on_ready = true;

                let cloned = self.clone();
                let refetch = Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
                return Task::batch([refetch, self.request_main_image_preview()]);
            }
            Message::HistoryPrevious => {
                // T105 rework (review 206 R3): the pressed index, before
                // the move - whether ← disables *itself* (a replacement,
                // reaching the new index `0`) is a property of this
                // transition, not of the new state alone (which cannot
                // tell "reached 0 just now" from "was already 0").
                let pressed_index = self.history_index;
                self.history_index -= 1;
                // T105 rework (review 206 round 4/R10): this arm's own
                // press already places focus synchronously below (on
                // the other arrow, or by leaving it on this one via
                // `keeps_focus`) - the refetch's later `SimilarMedia
                // Ready` must not move it again.
                self.strip_focus_on_ready = false;

                let cloned = self.clone();
                let refetch = Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
                let preview = self.request_main_image_preview();
                if pressed_index == 1 {
                    // The new index is 0: ← just disabled itself -
                    // focus → instead, in this same update.
                    return Task::batch([focus(Self::HISTORY_NEXT_ID), refetch, preview]);
                }
                return Task::batch([refetch, preview]);
            }
            Message::HistoryNext => {
                let pressed_index = self.history_index;
                self.history_index += 1;
                // Same reasoning as `HistoryPrevious` above.
                self.strip_focus_on_ready = false;

                let cloned = self.clone();
                let refetch = Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
                let preview = self.request_main_image_preview();
                if pressed_index + 2 == self.history.len() {
                    // The new index is `len - 1`: → just disabled
                    // itself - focus ← instead, in this same update.
                    return Task::batch([focus(Self::HISTORY_PREVIOUS_ID), refetch, preview]);
                }
                return Task::batch([refetch, preview]);
            }
            Message::OpenWithDefault => {
                let path = self.history[self.history_index].clone();
                let _ = file_handle::FileHandle::open_with_default(&path);
            }
            Message::FileManagerShow => {
                let path = self.history[self.history_index].clone();
                let _ = file_handle::FileHandle::show(&path);
            }
            Message::CacheLookupStrategyChanged(x) => {
                self.cache_lookup_strategy = x;
                // T105 rework (review 206 round 4/R10): the select
                // itself already keeps/moves focus on its own press -
                // this refetch's result must not move it again.
                self.strip_focus_on_ready = false;

                let cloned = self.clone();
                return Task::perform(
                    async move { cloned.similar_media() },
                    Message::SimilarMediaReady,
                );
            }
            Message::MediaItemEnter(path_str) => self.hovered_media_item_path_str = Some(path_str),
            Message::MediaItemExit => self.hovered_media_item_path_str = None,
            // Review 209, R8: a double click toggling actual-size while
            // the preview is `Loading`/`Unavailable` would be a visible
            // change handoff §6.3 says must not happen ("the double-
            // click toggle does nothing visible there") - in actual-
            // size mode the scrollable runs both ways, so the words
            // would become one long line scrolling sideways instead of
            // the fixed, centred sentence `full()` draws. Only `Shown`
            // has an actual size worth toggling to begin with.
            Message::ViewSizeToggle => {
                let path = self.history[self.history_index].clone();
                if matches!(
                    self.preview_store.preview(&path),
                    crate::media_preview::Preview::Shown(_)
                ) {
                    self.actual_size = !self.actual_size;
                }
            }
            Message::CloseClick => (),
            Message::CacheLookupSelectOpenChanged(open) => self.cache_lookup_select_open = open,
            Message::SelectCurrentItem(index) => {
                self.current_strip_index = Some(index);
                // T110 (handoff §6.4, R9): a click only ever sets which
                // item is current (compatibility §12 - unchanged by
                // this task), but the clicked item is, by definition,
                // already on screen, so its preview was already
                // requested by the last real scroll; this union mainly
                // matters for `Move` below, kept here too for the same
                // reason `request_strip_previews`'s own doc comment
                // gives.
                return self.request_strip_previews();
            }
            Message::Move(mv) => {
                let len = self.similar_media.len();
                if len == 0 {
                    return Task::none();
                }
                let current = self.current_strip_index.unwrap_or(0);
                let new_index = match mv {
                    Move::Left => current.saturating_sub(1),
                    Move::Right => (current + 1).min(len - 1),
                };
                self.current_strip_index = Some(new_index);
                // T110 (handoff §6.4, R9): a programmatic scroll
                // (snora's `into_view`, following this `focus`) does
                // not fire `on_scroll` - `request_strip_previews`'s own
                // union of `self.current_strip_index` is what asks for
                // this item's preview regardless.
                let preview_task = self.request_strip_previews();
                return Task::batch([focus(Self::CURRENT_STRIP_ITEM_ID), preview_task]);
            }
            // Opening the item is the caller's concern (the same as
            // `SimilarMediaItemDoubleClicked`, which `App::handle_
            // media_focus_dialog_message` does not even intercept today -
            // it reaches `self.update` and is handled right above).
            // `Activate` carries no path of its own; the caller reads
            // `current_strip_item_path()` and dispatches the same
            // `SimilarMediaItemDoubleClicked` this arm already handles.
            Message::Activate => (),
            Message::PreviewResult(result) => self.preview_store.apply_result(result),
            Message::StripScrolled(viewport) => {
                self.strip_last_viewport = Some(crate::media_preview::Viewport {
                    scroll_offset: viewport.absolute_offset().x,
                    viewport_extent: viewport.bounds().width,
                });
                return self.request_strip_previews();
            }
            Message::StripPreviewResult(result) => self.strip_preview_store.apply_result(result),
            // T110 (review 209 round 3, R12/R13): a real measurement of
            // the strip's own scrollable - see `remeasure`'s own doc
            // comment and `request_strip_previews`'s on why this is the
            // path that actually fixes R12, not merely a duplicate of
            // what `StripScrolled` already does.
            Message::StripRemeasured(measured) => {
                if !measured.found {
                    return Task::none();
                }
                self.strip_last_viewport = Some(crate::media_preview::Viewport {
                    scroll_offset: measured.scroll_offset,
                    viewport_extent: measured.viewport_extent,
                });
                return self.request_strip_previews();
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests;
