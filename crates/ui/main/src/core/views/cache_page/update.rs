use std::path::PathBuf;

use iced::Task;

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
                Internal::RefreshPressed => self.load_task(),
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
                    Some(max_bytes) => {
                        self.prune_busy = true;
                        Task::done(Message::Event(Event::PruneRequest(max_bytes)))
                    }
                    None => Task::none(),
                },
                Internal::RowsLoaded(Ok(load)) => {
                    self.rows = load.rows;
                    self.footprint = load.footprint;
                    self.load_error = None;
                    self.busy = false;
                    self.loaded = true;
                    Task::none()
                }
                Internal::RowsLoaded(Err(err)) => {
                    self.load_error = Some(err.message);
                    self.busy = false;
                    self.loaded = true;
                    Task::none()
                }
            },
        }
    }
}

#[cfg(test)]
mod tests;
