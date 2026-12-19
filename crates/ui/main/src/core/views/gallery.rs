use std::{collections::BTreeMap, path::PathBuf};

#[cfg(test)]
mod filter_clear_focuses_filter_field;
pub mod geometry;
pub mod message;
mod update;
mod view;

const SPACING: u16 = 10;

/// Gallery state: holds the directory-to-thumbnails mapping, the
/// filename filter string, and (T087) which item is current.
///
/// T089 (RFC 048 §2): the inner map is keyed by the file's own path
/// string (`BTreeMap`, not a hash map), so iterating it - which is what
/// `view.rs` does to lay out a folder's thumbnails - visits files in
/// code-point order. It used to be `iced::wgpu::naga::FastHashMap`, the
/// GPU shader compiler's hash map pulled in by accident for a UI type,
/// whose iteration order is stable within one run but arbitrary between
/// runs and meaningless to a user.
#[derive(Default)]
pub struct Gallery {
    dir_path_thumbnail_path_map: BTreeMap<PathBuf, BTreeMap<String, String>>,
    filter: String,
    /// T087 (RFC 054 §3.5, handoff §6.2): the current item's own key
    /// (the full canonicalized path string `dir_path_thumbnail_path_map`
    /// keys its inner maps by - `app/src/core/update/cache.rs`'s
    /// `dir_path_thumbnail_path_map` builder), globally unique across
    /// every folder, so one `Option<String>` is enough identity - no
    /// need to carry the folder alongside it. `None` only while the
    /// gallery (after the filter, if any) has no visible item at all.
    current: Option<String>,
}

impl Gallery {
    /// T087: the one `snora::design::control` id every render gives to
    /// whichever item is current - never more than one at a time
    /// (handoff §6.2, §10: "one control per thumbnail" is prohibited).
    pub const CURRENT_ITEM_ID: &'static str = "gallery-current-item";
    /// T087 (handoff §6.3): the id of the container the grid is drawn
    /// inside, measured by `Responsive` and read again, by id, when an
    /// arrow key needs the same width `grid_geometry` the view just drew
    /// with - the "one place" both read from (handoff §6.3), rather than
    /// a second, separately cached measurement.
    pub const GRID_WIDTH_SENSOR_ID: &'static str = "gallery-grid-width-sensor";
    /// T087 (handoff §14): the scrollable the grid lives in, so the
    /// current item can be scrolled into view after a move.
    pub const SCROLLABLE_ID: &'static str = "gallery-scrollable";
    /// T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`, handoff
    /// §6.2): the filter's own text field. `FilterClear`'s ✕ disables
    /// *itself* once the filter is empty (`on_press_maybe(filter_active
    /// .then_some(..))`, `view.rs`) - a replacement, not a disclosure
    /// (`.keeps_focus` would do nothing for a control with no handler) -
    /// so `update.rs` focuses this field explicitly instead, in the same
    /// `update` that clears the filter.
    pub const FILTER_INPUT_ID: &'static str = "gallery-filter-input";

    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_dir_path_thumbnail_path_map(
        &mut self,
        value: BTreeMap<PathBuf, BTreeMap<String, String>>,
    ) {
        self.dir_path_thumbnail_path_map = value;
        self.reconcile_current();
    }

    /// T089: renamed from `embedding_cached` (review 134; RFC 047 §3.4
    /// already stopped treating this as an embedding signal). This reads
    /// nothing about embeddings - it is a `&self` read of whether any
    /// folder has more than one file, which is what makes a *Similar
    /// pairs* search meaningful at all regardless of whether embedding
    /// ever ran.
    pub fn has_a_folder_with_two_files(&self) -> bool {
        self.dir_path_thumbnail_path_map
            .iter()
            .any(|x| 1 < x.1.len())
    }

    /// T087 (handoff §6.2): every visible entry (after the filter, if
    /// any), in render order - one flat sequence across every folder,
    /// in the exact order `view.rs`'s `columns_in_rows` draws them in
    /// (folder by folder, each folder's own files in map order). The
    /// arrow math (`update.rs`) reads this same sequence, never a
    /// second one of its own.
    pub(crate) fn visible_entries(&self) -> Vec<(&PathBuf, &String, &String)> {
        let filter_lc = self.filter.to_lowercase();
        let filter_active = !filter_lc.is_empty();
        self.dir_path_thumbnail_path_map
            .iter()
            .flat_map(move |(dir, files)| {
                let filter_lc = filter_lc.clone();
                files
                    .iter()
                    .filter(move |(path, _)| !filter_active || filename_matches(path, &filter_lc))
                    .map(move |(path, thumbnail)| (dir, path, thumbnail))
            })
            .collect()
    }

    /// T087 (handoff §6.2): keeps the current item if it still exists
    /// (by its path key) after the map or the filter changed; otherwise
    /// falls back to the first visible entry; `None` only when there is
    /// none. Called from every place either can change
    /// (`set_dir_path_thumbnail_path_map`, `FilterChanged`,
    /// `FilterClear`), so the view and the arrow math never see a
    /// `current` that has quietly stopped existing.
    pub(crate) fn reconcile_current(&mut self) {
        let entries = self.visible_entries();
        let still_exists = self
            .current
            .as_ref()
            .is_some_and(|cur| entries.iter().any(|(_, path, _)| *path == cur));
        if !still_exists {
            self.current = entries.first().map(|(_, path, _)| (*path).clone());
        }
    }

    /// The current item's real, absolute path - `None` for an empty
    /// gallery. Used to open it (Enter, same as a double click).
    pub fn current_item_path(&self) -> Option<PathBuf> {
        self.current.as_ref().map(PathBuf::from)
    }

    #[cfg(test)]
    pub(crate) fn files_in_dir_in_render_order(&self, dir: &PathBuf) -> Vec<String> {
        self.dir_path_thumbnail_path_map
            .get(dir)
            .map(|files| files.keys().cloned().collect())
            .unwrap_or_default()
    }
}

/// Case-insensitive filename match: checks only the last path component.
/// Shared by `view.rs` (the same rule, read from one place) and
/// `visible_entries` above.
pub(crate) fn filename_matches(path: &str, filter_lc: &str) -> bool {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase().contains(filter_lc))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests;
