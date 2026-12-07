use std::path::{Path, PathBuf};

use iced::Task;
use iced::widget::Id;
use iced::widget::operation::{RelativeOffset, snap_to};
use iced_swdir_tree::{DirectoryFilter, DirectoryTree, DirectoryTreeEvent, SelectionMode};

use message::{Internal, Message};

pub mod message;
mod update;
pub mod view;

/// Stable Id for the aside's outer scrollable — used to snap the
/// viewport to the selected directory after the expand cascade completes.
pub(crate) const SCROLLABLE_ID: &str = "aside-tree-scroll";

/// T087 (RFC 054 §3.5, handoff §6.5): the folder tree's one Tab stop -
/// wraps the whole tree in a single `snora::design::control` so Tab
/// reaches it once, not once per row (handoff §10), regardless of how
/// many directories are visible (RFC 048). `pub`, not `pub(crate)`: the
/// app's own key routing (`app/src/core/update/keyboard.rs`) needs it
/// to tell whether the tree currently holds focus - `on_key` is not
/// available on `snora::Control` (see `aside/view.rs`'s own doc
/// comment), so that routing happens one layer up from here.
pub const TREE_CONTROL_ID: &str = "aside-tree-control";

pub struct Aside {
    pub(crate) tree: DirectoryTree,
    pub(crate) processing: bool,
    /// Remaining ancestor paths to expand, outermost-first.
    /// Populated by `expand_to`; drained one entry per `Loaded` event.
    pub(crate) expand_queue: Vec<PathBuf>,
    /// The directory the current cascade is targeting, stored so
    /// `finish_expand` can select and scroll to it when the queue empties.
    pub(crate) expand_target: Option<PathBuf>,
}

impl Aside {
    /// Create a new `Aside` rooted at the filesystem root so all
    /// parent directories are always visible.
    pub fn new(processing: bool) -> Self {
        let root = filesystem_root();
        let tree = DirectoryTree::new(root).with_filter(DirectoryFilter::FoldersOnly);
        Self {
            tree,
            processing,
            expand_queue: Vec::new(),
            expand_target: None,
        }
    }

    /// Expand the tree from the root down to `target`, one async level
    /// at a time, then select and scroll to it.
    ///
    /// Issues `Toggled(root)` immediately; each `Loaded` event advances
    /// the cascade one level; when the queue is empty `ExpandDone` fires,
    /// selecting the target row and snapping the scroll to it.
    pub fn expand_to(&mut self, target: &Path) -> Task<Message> {
        self.expand_queue.clear();
        self.expand_target = Some(target.to_path_buf());

        let root = self.tree.root_path().to_path_buf();

        let Ok(rel) = target.strip_prefix(&root) else {
            return Task::none();
        };

        // Build the outermost-first list of ancestor paths:
        // [root/a, root/a/b, …, target]
        // `rel.ancestors()` yields deepest-first relative suffixes;
        // filter the empty one, collect, then reverse.
        let mut ancestors: Vec<PathBuf> = rel
            .ancestors()
            .filter(|s| !s.as_os_str().is_empty())
            .map(|suffix| root.join(suffix))
            .collect();
        ancestors.reverse();

        self.expand_queue = ancestors;

        self.tree
            .update(DirectoryTreeEvent::Toggled(root))
            .map(|e| Message::Internal(Internal::TreeEvent(e)))
    }

    /// Pop and issue the next queued `Toggled`. When the queue empties,
    /// emit `ExpandDone` so the handler can select + scroll to the target.
    pub fn advance_expand(&mut self) -> Task<Message> {
        if let Some(next) = self.expand_queue.first().cloned() {
            self.expand_queue.remove(0);
            return self
                .tree
                .update(DirectoryTreeEvent::Toggled(next))
                .map(|e| Message::Internal(Internal::TreeEvent(e)));
        }
        Task::done(Message::Internal(Internal::ExpandDone))
    }

    /// Called on `ExpandDone`: select the target row and snap the outer
    /// scrollable's viewport to the end so the selected row is visible.
    pub fn finish_expand(&mut self) -> Task<Message> {
        if let Some(target) = self.expand_target.take() {
            let _ = self.tree.update(DirectoryTreeEvent::Selected(
                target,
                true,
                SelectionMode::Replace,
            ));
            let snap: Task<Message> = snap_to(Id::new(SCROLLABLE_ID), RelativeOffset::END);
            return snap;
        }
        Task::none()
    }

    /// Rebuild the tree (re-rooted at the filesystem root) and expand
    /// to `path`. Called when the user navigates via header or file-picker.
    pub fn update_dir_tree(&mut self, path: &Path) -> Task<Message> {
        let root = filesystem_root();
        self.tree = DirectoryTree::new(root).with_filter(DirectoryFilter::FoldersOnly);
        self.expand_to(path)
    }

    pub fn set_processing(&mut self, processing: bool) {
        self.processing = processing;
    }

    /// T087 (handoff §6.5): the app's own key routing calls this once it
    /// has found (by `TREE_CONTROL_ID`) that the tree currently holds
    /// focus - `self.tree` stays `pub(crate)`, this is the one capability
    /// exposed instead. Pure (`&self`, same as `DirectoryTree::handle_key`
    /// itself): the caller still feeds the resulting event back through
    /// `Aside::update` like any other, via `Message::Internal(Internal::
    /// TreeEvent(event))`.
    pub fn handle_key(
        &self,
        key: &iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Option<DirectoryTreeEvent> {
        self.tree.handle_key(key, modifiers)
    }
}

/// Returns the filesystem root: `/` on Unix, `C:\` on Windows.
fn filesystem_root() -> PathBuf {
    #[cfg(unix)]
    {
        PathBuf::from("/")
    }
    #[cfg(windows)]
    {
        PathBuf::from("C:\\")
    }
}

#[cfg(test)]
mod tests;
