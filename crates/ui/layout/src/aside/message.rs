use std::path::PathBuf;

use iced_swdir_tree::DirectoryTreeEvent;

#[derive(Debug, Clone)]
pub enum Message {
    Event(Event),
    Internal(Internal),
}

/// Events that bubble up to the parent application.
#[derive(Debug, Clone)]
pub enum Event {
    DirSelect(PathBuf),
}

/// Internal routing: async scan results and drag machinery from the tree widget.
#[derive(Debug, Clone)]
pub enum Internal {
    TreeEvent(DirectoryTreeEvent),
    /// Emitted when the expand cascade finishes: scroll the tree into view.
    ExpandDone,
    /// T087 (RFC 054 §3.5, handoff §6.5): the tree's one wrapping
    /// `snora::design::control` published a press - Enter or Space on
    /// the Tab stop. `snora_interaction::Control::on_press` carries one
    /// message for both keys (RFC-134 ruling 1: Enter and Space are the
    /// control's own, never `on_key`'s), so this names the ambiguity
    /// rather than hiding it: both are treated as
    /// `DirectoryTree::handle_key`'s `Enter` binding (toggle the
    /// selected directory). `Space`'s own distinct binding (toggle the
    /// active path in/out of the *selected set*) is unreachable through
    /// this control - a documented simplification, not a silent loss,
    /// and harmless today since arama's own tree UI never exposes a
    /// multi-select action that would read that set.
    TreeConfirm,
}
