use std::path::PathBuf;

use iced::Task;
use iced::widget::operation::focus;

use crate::core::focus::unfocus_stale;

use super::{
    CachePage,
    message::{Event, Internal, Message},
    parse_mib_target,
};

impl CachePage {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Event(_) => Task::none(),
            Message::Internal(message) => match message {
                Internal::FilterInput(s) => {
                    self.filter = s;
                    Task::none()
                }
                Internal::DirInput(s) => {
                    self.dir_input = s;
                    Task::none()
                }
                Internal::PruneTargetInput(s) => {
                    self.prune_target_input = s;
                    Task::none()
                }
                Internal::RefreshPressed => {
                    // T105 rework (review 206 R3): `load_task` sets
                    // `self.busy = true` synchronously, right here, in
                    // this same `update` - which is what disables the
                    // Refresh button itself (`view.rs`'s own `on_press_
                    // maybe(if self.busy { None } ...)`) - a
                    // replacement. The architect decided the
                    // successor: the *Filter by path* field.
                    Task::batch([focus(Self::FILTER_INPUT_ID), self.load_task()])
                }
                Internal::CachePressed => {
                    let path = PathBuf::from(self.dir_input.trim());
                    // The app validates further; the page only emits the
                    // request for non-empty input.
                    if path.as_os_str().is_empty() {
                        Task::none()
                    } else {
                        Task::done(Message::Event(Event::CacheRequest(path)))
                    }
                }
                Internal::PrunePressed => match parse_mib_target(&self.prune_target_input) {
                    // T100: whether a prune may actually start is the
                    // app's `CacheActivity` to decide (and to re-check,
                    // handoff §6.4) - this page only emits the request.
                    Some(max_bytes) => Task::done(Message::Event(Event::PruneRequest(max_bytes))),
                    None => Task::none(),
                },
                Internal::RowsLoaded(Ok(load)) => {
                    self.rows = load.rows;
                    self.footprint = load.footprint;
                    self.load_error = None;
                    self.busy = false;
                    self.loaded = true;
                    // T105 rework (review 206 round 2/R7): `self.busy`
                    // just above is what re-enables Refresh
                    // (`view.rs`'s own `on_press_maybe(if self.busy {
                    // None } ..)`), in a later, separate `update` call
                    // from the one that disabled it (`Internal::
                    // RefreshPressed`, which already issued its own
                    // `focus(FILTER_INPUT_ID)` at press time) - exactly
                    // the same stale-focus race *Prune* has (see
                    // `crate::core::focus`'s own doc comment). Clear Refresh's
                    // own leftover focus by its id, once, right here;
                    // wherever focus actually is is left untouched.
                    unfocus_stale(CachePage::REFRESH_BUTTON_ID)
                }
                Internal::RowsLoaded(Err(err)) => {
                    self.load_error = Some(err.message);
                    self.busy = false;
                    self.loaded = true;
                    // Same reasoning as the `Ok` arm just above - a
                    // failed reload re-enables Refresh exactly the
                    // same way.
                    unfocus_stale(CachePage::REFRESH_BUTTON_ID)
                }
            },
        }
    }
}

#[cfg(test)]
mod tests;
