use std::collections::HashSet;
use std::path::PathBuf;

use arama_ui_widgets::media_preview;
use iced::Task;
use iced::widget::operation::focus;

use crate::components::gallery::image_cell;

use super::{
    Gallery, SPACING,
    geometry::{grid_geometry, move_down, move_up, visual_rows},
    message::{Message, Move},
};

impl Gallery {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ImageCellMessage(image_cell::message::Message::SelectCurrent(path)) => {
                self.current = Some(path.to_string_lossy().to_string());
                Task::none()
            }
            Message::ImageCellMessage(_) => Task::none(),
            Message::CursorExit => Task::none(),
            // T110 (review 209 round 4, R18): the filter changes which
            // entries exist in the tree at all, which can strand a path
            // `visibility` still thinks is near/in view with no sensor
            // ever telling it so (`prune_and_reconcile`'s own doc
            // comment) - unlike the old design, nothing here needs to
            // ask for a fresh measurement: whatever is actually on
            // screen fires its own sensor on the very next redraw.
            Message::FilterChanged {
                filter,
                window_scale_factor,
            } => {
                self.filter = filter;
                self.reconcile_current();
                self.prune_and_reconcile(window_scale_factor)
            }
            Message::FilterClear {
                window_scale_factor,
            } => {
                self.filter.clear();
                self.reconcile_current();
                // T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`,
                // handoff §6.2): the ✕ disables itself once the filter
                // is empty (`view.rs`'s `on_press_maybe(filter_active
                // .then_some(..))`), so it is a replacement, not a
                // disclosure - focus its successor, the filter field
                // itself, explicitly, in this same `update`.
                Task::batch([
                    focus(Self::FILTER_INPUT_ID),
                    self.prune_and_reconcile(window_scale_factor),
                ])
            }
            Message::Move {
                mv,
                available_width,
                thumbnail_size,
            } => self.move_current(mv, available_width, thumbnail_size),
            // T087 (handoff §6.2, §6.7): opening the item is an App-
            // level concern (the same dialog `ImageSelect` opens) -
            // `app/src/core/update/ui.rs`'s `handle_gallery_message`
            // reads `current_item_path()` for this; nothing to do here.
            Message::Activate => Task::none(),
            Message::PreviewResult(result) => {
                self.preview_store.apply_result(result);
                Task::none()
            }
            // T110 (review 209 round 4, R18): the outer sensor's own
            // `on_show`/`on_hide` - a cell came within, or left, the
            // one-screen prefetch margin. See `arama_ui_widgets::
            // media_preview::visibility`'s own doc comment for the full
            // design.
            Message::CellNear(path, window_scale_factor) => {
                self.visibility.mark_near(path);
                self.reconcile(window_scale_factor)
            }
            Message::CellFar(path, window_scale_factor) => {
                self.visibility.unmark_near(&path);
                self.reconcile(window_scale_factor)
            }
            // The inner sensor's own `on_show`/`on_hide`/`on_resize` - a
            // cell is now strictly on screen (with its real rendered
            // size, `side_px`'s source), left the screen entirely, or
            // changed size while still shown (the thumbnail-size slider,
            // most commonly - no separate wiring needed for that
            // trigger any more).
            Message::CellInView(path, size, window_scale_factor) => {
                self.visibility.mark_in_view(path, size);
                self.reconcile(window_scale_factor)
            }
            Message::CellOutOfView(path, window_scale_factor) => {
                self.visibility.unmark_in_view(&path);
                self.reconcile(window_scale_factor)
            }
            Message::CellResized(_path, size, window_scale_factor) => {
                self.visibility.note_resize(size);
                self.reconcile(window_scale_factor)
            }
            // T110 (review 209 round 4, R18): the window's scale factor
            // changed with no cell's own logical bounds moving at all,
            // so no sensor fires on its own - `App` dispatches this
            // explicitly (`Message::WindowScaleFactorChanged`).
            Message::Rescaled(window_scale_factor) => self.reconcile(window_scale_factor),
        }
    }

    /// T110 (review 209 round 4, R18): the filter (and, via `Gallery::
    /// set_dir_path_thumbnail_path_map`, a map rebuild) can each drop a
    /// path from the tree entirely - a widget tree position simply
    /// stops existing, so no sensor is left anywhere to ever fire its
    /// `on_hide` for it (`Visibility::retain`'s own doc comment: a
    /// sensor whose widget leaves the tree sends no `on_hide` at all).
    /// Pruning to whatever is visible right now, before reconciling,
    /// means a path that just left is not kept "wanted" a moment longer
    /// than it needs to be.
    fn prune_and_reconcile(&mut self, window_scale_factor: f32) -> Task<Message> {
        let still_present: HashSet<PathBuf> = self
            .visible_entries()
            .iter()
            .map(|(_, _, thumbnail)| PathBuf::from(*thumbnail))
            .collect();
        self.visibility.retain(&still_present);
        self.reconcile(window_scale_factor)
    }

    /// T110 (review 209 round 4, R18): the one place `self.visibility`'s
    /// two sets turn into a `PreviewStore::sync_wanted` call - shared by
    /// every message above that can change either set, or the size or
    /// scale a cell is decoded at. `side_px` comes from the most
    /// recently reported real size of an in-view cell
    /// (`Visibility::last_known_size`, handoff §6.4) - `None` only
    /// before any sensor has ever fired at all, in which case there is
    /// nothing yet to request at a known-correct size, so this is a
    /// deliberate no-op (not a guess at one - the very next sensor to
    /// fire reconciles again with a real size).
    pub(super) fn reconcile(&mut self, window_scale_factor: f32) -> Task<Message> {
        let Some(cell_size) = self.visibility.last_known_size() else {
            return Task::none();
        };
        let entries = self.visible_entries();
        let display_order: Vec<PathBuf> = entries
            .iter()
            .map(|(_, _, thumbnail)| PathBuf::from(*thumbnail))
            .collect();
        let (visible_paths, margin_paths) = self.visibility.ordered(&display_order);
        let side_px = media_preview::side_px(cell_size.width.round() as u32, window_scale_factor);
        self.preview_store.sync_wanted(
            &visible_paths,
            &margin_paths,
            media_preview::Fit::Cover { side_px },
            Message::PreviewResult,
        )
    }

    /// T110 (review 209 round 3, R13; review 209 round 4, R18): call
    /// after anything app-level that leaves the map's own paths
    /// unchanged but may have changed what the cache holds for them -
    /// a prune (`app/src/core/update/cache.rs`'s `handle_cache_prune_
    /// finished`, the one caller: "Prune removes cache entries, not
    /// files from the gallery's own map"). No path left the tree, so
    /// `self.visibility` needs no pruning of its own - only a
    /// freshness check (`invalidate_stale`) and a reconcile, so every
    /// currently-wanted preview whose cache entry the prune just
    /// touched is asked for again rather than left stale.
    pub fn refresh_visible(&mut self, window_scale_factor: f32) -> Task<Message> {
        let still_present: Vec<PathBuf> = self
            .visible_entries()
            .iter()
            .map(|(_, _, thumbnail)| PathBuf::from(*thumbnail))
            .collect();
        self.preview_store.invalidate_stale(still_present);
        self.reconcile(window_scale_factor)
    }

    /// Reset the filename filter. Called when the selected directory changes.
    pub fn clear_filter(&mut self) {
        self.filter.clear();
        self.reconcile_current();
    }

    /// T087 (RFC 054 §3.5, handoff §6.2, §6.3): moves `current` by one
    /// of the six directions, clamped at the ends (never wrapping -
    /// handoff §10), then asks the current item's control to take
    /// focus again and scrolls it into view.
    ///
    /// T087 rework (review 202 R1): ↑/↓ move through [`visual_rows`],
    /// the same row model `view.rs`'s `columns_in_rows` draws from -
    /// never a flat `± columns` over `entries`, which lands on the
    /// wrong item whenever a folder's row is not full. ← and → stay a
    /// flat move over `entries` (reading order across every folder,
    /// unaffected by row boundaries - handoff §6.2).
    ///
    /// T110 (review 209 round 4, R18): no explicit preview request for
    /// the newly-current item any more. Under the old design this had
    /// to ask directly, because a programmatic scroll (snora's
    /// `into_view`, following the `focus` below) never fires
    /// `on_scroll`. A sensor does not care what moved a cell into
    /// view: it fires on the very next redraw regardless, the same as
    /// any other cell that enters the viewport for any reason.
    fn move_current(
        &mut self,
        mv: Move,
        available_width: f32,
        thumbnail_size: u16,
    ) -> Task<Message> {
        let entries = self.visible_entries();
        if entries.is_empty() {
            return Task::none();
        }

        let geometry = grid_geometry(available_width, thumbnail_size, SPACING);
        let current_index = self
            .current
            .as_ref()
            .and_then(|current| entries.iter().position(|(_, path, _)| *path == current))
            .unwrap_or(0);
        let last = entries.len() - 1;

        let new_index = match mv {
            Move::Left => current_index.saturating_sub(1),
            Move::Right => (current_index + 1).min(last),
            Move::Up | Move::Down => {
                let dirs: Vec<&PathBuf> = entries.iter().map(|(dir, _, _)| *dir).collect();
                let rows = visual_rows(&dirs, geometry.columns);
                if mv == Move::Up {
                    move_up(&rows, current_index)
                } else {
                    move_down(&rows, current_index)
                }
            }
            Move::Home => 0,
            Move::End => last,
        };

        self.current = Some(entries[new_index].1.clone());

        // T101 (snora 0.69 §6.8; 0.69 guide §3, "Delete any scrolling
        // of your own that did this"): snora's own `snora_interaction::
        // into_view` scrolls the gallery's own scrollable when the
        // newly-current item's control falls outside it, for any focus
        // moved without the pointer - `focus(Self::CURRENT_ITEM_ID)`
        // below included - by walking the whole tree `Inert` wraps
        // (`app/src/core/view.rs`'s skeleton) for any `Scrollable`,
        // generically. Proven in arama's own build (handoff §10):
        // `app/src/core/tests/gallery_current_item_scroll.rs` moves
        // `current` to the last of 40 items in a short window, applies
        // this same focus operation, and finds it scrolled fully into
        // view after one redraw with no code of arama's own doing it.
        focus(Self::CURRENT_ITEM_ID)
    }
}

#[cfg(test)]
mod tests;
