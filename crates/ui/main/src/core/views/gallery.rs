use std::{collections::BTreeMap, path::PathBuf};

use arama_ui_widgets::media_preview::PreviewStore;

#[cfg(test)]
mod draws_without_panicking_on_tiny_skia;
#[cfg(test)]
mod filter_clear_focuses_filter_field;
pub mod geometry;
pub mod message;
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
    /// `Handle::from_path`. `update.rs`'s `Message::Scrolled` is what
    /// keeps this in sync with what is actually on screen.
    preview_store: PreviewStore,
    /// T110 (handoff §6.4, R9): the grid's own scrollable viewport, as
    /// of the last real `on_scroll` - `None` before the first scroll
    /// event (handoff §6.4: "its size before the first scroll"; see
    /// `view.rs`'s own doc comment for what fills the gap). Kept so a
    /// programmatic move (Home/End/arrows - `update.rs`'s
    /// `move_current`) can ask for previews again around the *new*
    /// current item without waiting for a real scroll event that,
    /// for a focus-driven scroll, never comes (snora's `into_view`
    /// does not fire `on_scroll` - confirmed in round 1 by reading
    /// `iced_widget::scrollable`'s source).
    last_viewport: Option<arama_ui_widgets::media_preview::Viewport>,
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            dir_path_thumbnail_path_map: BTreeMap::new(),
            filter: String::new(),
            current: None,
            preview_store: PreviewStore::new(GALLERY_PREVIEW_BUDGET_BYTES),
            last_viewport: None,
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

    pub fn set_dir_path_thumbnail_path_map(
        &mut self,
        value: BTreeMap<PathBuf, BTreeMap<String, String>>,
    ) {
        // T110 (handoff §6.4, R9): a map rebuild (indexing, Prune, a
        // folder change) drops previews whose path left the map and
        // marks every kept one for a freshness check - no file access
        // here (review 209, R2), and no decode either: the *next*
        // `Message::Scrolled` or programmatic move is what actually
        // re-requests what is on screen, by which point this store
        // already knows which of those requests can skip decoding
        // (unchanged) versus must (changed) - see `store.rs`'s own doc
        // comment on `invalidate_stale`. Until then, a cell's old image
        // stays exactly as shown (no flicker) - a known trade of this
        // round: a cell whose underlying file changed is not refreshed
        // the instant a rebuild happens if the user does not scroll or
        // move afterward (flagged in the review-request package).
        let still_present = value
            .values()
            .flat_map(|files| files.values())
            .map(PathBuf::from);
        self.preview_store.invalidate_stale(still_present);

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
