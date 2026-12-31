use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
};

use arama_ui_widgets::media_preview::{PreviewStore, Visibility};

#[cfg(test)]
mod a_filter_change_reuses_a_tree_position_for_a_different_file;
#[cfg(test)]
mod a_real_gallery_stays_within_budget_while_scrolled;
#[cfg(test)]
mod draws_without_panicking_on_tiny_skia;
#[cfg(test)]
mod filter_clear_focuses_filter_field;
pub mod geometry;
pub mod message;
#[cfg(test)]
mod sensors_fire_without_a_message_from_the_test;
mod update;
mod view;

const SPACING: u16 = 10;

/// T110 (handoff §6.4): "the gallery: 256 MiB" - measured in T110's own
/// review-request package, §15 (how many 224px `Fit::Cover` thumbnails
/// that holds, against a real library's own scroll behaviour).
const GALLERY_PREVIEW_BUDGET_BYTES: u64 = 256 * 1024 * 1024;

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
    /// T110 (handoff §6.4, R9): every cell's thumbnail, decoded by
    /// arama itself off the UI thread - `view.rs` draws each cell's
    /// `Preview` with `media_preview::view::compact` instead of a
    /// `Handle::from_path`. `self.visibility`, below, is what keeps
    /// this in sync with what is actually on screen.
    preview_store: PreviewStore,
    /// T110 (review 209 round 4, R18): which cells are strictly on
    /// screen right now, and which sit in the one-screen margin around
    /// them - kept up to date by each cell's own two `iced::widget::
    /// Sensor`s (`view.rs`'s `render_cell`), not by computing a range
    /// from a scroll offset. See `arama_ui_widgets::media_preview::
    /// visibility`'s own doc comment for why.
    visibility: Visibility,
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            dir_path_thumbnail_path_map: BTreeMap::new(),
            filter: String::new(),
            current: None,
            preview_store: PreviewStore::new(GALLERY_PREVIEW_BUDGET_BYTES),
            visibility: Visibility::new(),
        }
    }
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

    /// T110 (handoff §6.4, R9; review 209 round 4, R18): a map rebuild
    /// (indexing finished, a folder change) drops previews whose path
    /// left the map, marks every kept one for a freshness check - no
    /// file access here (review 209, R2). It also prunes `visibility`'s
    /// own two sets to the paths that still exist anywhere in the new
    /// map: a sensor whose widget tree position now holds a *different*
    /// file re-arms itself (keyed by path), but a position that simply
    /// stopped existing never fires `on_hide` at all, so without this
    /// prune a path that left the gallery entirely would stay "wanted"
    /// forever (`Visibility::retain`'s own doc comment). Finally it
    /// reconciles right away, so a path whose underlying cache file
    /// changed (`invalidate_stale`'s `needs_check`) but whose tree
    /// position is unchanged - so no sensor fires for it either - is
    /// still asked for again immediately, not only the next time some
    /// sensor happens to move.
    pub fn set_dir_path_thumbnail_path_map(
        &mut self,
        value: BTreeMap<PathBuf, BTreeMap<String, String>>,
        window_scale_factor: f32,
    ) -> iced::Task<message::Message> {
        let still_present: HashSet<PathBuf> = value
            .values()
            .flat_map(|files| files.values())
            .map(PathBuf::from)
            .collect();
        self.preview_store
            .invalidate_stale(still_present.iter().cloned());

        self.dir_path_thumbnail_path_map = value;
        self.reconcile_current();
        self.visibility.retain(&still_present);
        self.reconcile(window_scale_factor)
    }

    /// T110 (review 209 round 4, R17): leaving the Explorer page for
    /// Cache or Settings - the gallery's own view is not drawn there at
    /// all, so none of its sensors can fire an `on_hide` while away,
    /// however long indexing or a map rebuild takes in the meantime.
    /// Clearing both sets here means returning to Explorer finds them
    /// empty, so every cell that is actually on screen fires its own
    /// `on_show` fresh, from scratch, on the very next redraw - rather
    /// than trusting whatever the sets happened to hold from before the
    /// user left, which the time away may have made entirely wrong.
    pub fn clear_visibility(&mut self) {
        self.visibility.clear();
    }

    /// T110 (review 209 round 5 dispatch item 2): whether `clear_
    /// visibility`'s own two sets (`in_view`/`near`) are both empty -
    /// `app`'s own test for the `handle_nav_to` hook above needs to
    /// read this across the crate boundary, and `visibility` itself is
    /// private to this module.
    pub fn visibility_is_empty(&self) -> bool {
        self.visibility.in_view().is_empty() && self.visibility.near().is_empty()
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
