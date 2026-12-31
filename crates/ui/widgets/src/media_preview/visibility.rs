//! T110 (review 209 round 4, R18: the architect's correction to handoff
//! §6.4 - "cells report themselves in view with iced's sensor,
//! replacing on_scroll range arithmetic"): the shared piece every site
//! that lists media (the gallery grid, the media viewer's strip, the
//! *Similarity pairs* list) uses to know which cells are actually on
//! screen right now, and which sit in the one-screen-either-side
//! margin around them - without ever computing a scroll-offset-and-
//! row-extent range by hand. The previous design (`visible_range`,
//! removed this round) was replaced because iced's own `scrollable`
//! never fires `on_scroll` for content that already fits inside it,
//! and because every other trigger that can change what is visible - a
//! filter, a resize, the side panel, a page switch - had to be listed
//! by hand, and a missed one left cells blank (review 209 round 3's
//! R12, and round 4's R17, which found two more such triggers by
//! reading, not running).
//!
//! **How it works.** [`tracked`] wraps a cell in two
//! `iced::widget::Sensor`s, both keyed by the cell's own decode path so
//! a widget tree position reused for a different file re-arms rather
//! than staying "shown" for the file that used to be there there
//! (`Sensor`'s own `key`: iced keeps widget state by tree position, not
//! by identity - review 209 round 4's required key test is what proves
//! this):
//! - the **outer** sensor anticipates about one screen
//!   ([`MARGIN_ANTICIPATE_PX`]) - `on_show` marks the path *near*;
//!   `on_hide` un-marks it.
//! - the **inner** sensor has no anticipation - `on_show` marks the
//!   path *in view* and carries its real rendered size (used for
//!   `side_px` - handoff §6.4: "the size the cell is actually drawn
//!   at"); `on_hide` un-marks it; `on_resize` re-reports the size if it
//!   changes while still in view (the gallery's thumbnail-size slider,
//!   for example - no separate wiring needed for that trigger any
//!   more).
//!
//! A sensor whose widget leaves the tree entirely sends no `on_hide` at
//! all (`iced_widget-0.14.2/src/sensor.rs`: its state is dropped along
//! with the tree) - [`Visibility::retain`] is what a site calls instead,
//! at the two points that can happen without any sensor telling it: a
//! map rebuild or a filter change. A missed `retain` call only costs
//! memory and an extra decode (a stale path stays "wanted" a little
//! longer than it needs to) - never a blank cell. That is the direction
//! review 209 round 4 says a mistake here should fail in.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use iced::widget::Sensor;
use iced::{Element, Size};

/// About one screen - the outer sensor's own anticipation distance
/// (handoff §6.4: "an outer sensor with anticipate of about one
/// screen"). Deliberately approximate: it only widens or narrows the
/// prefetch margin, never the strictly-in-view set, so an imprecise
/// value only changes how much is pre-warmed, never whether an
/// on-screen cell is requested.
pub const MARGIN_ANTICIPATE_PX: f32 = 800.0;

/// The two sets a site keeps: which paths are strictly on screen right
/// now, and which sit in the prefetch margin around them - plus the
/// most recently reported real size of an in-view cell, used to
/// compute `side_px`.
///
/// Review 209, R22: a per-path **count**, not a `HashSet` - the same
/// file can legitimately have more than one sensor reporting it at
/// once (the *Similarity pairs* list shows one file in several rows
/// when it is close to more than one other file). A `HashSet` cannot
/// tell that apart from one sensor: row 1's `on_hide` would remove the
/// path entirely while row 2's sensor still shows it, leaving row 2's
/// file unprotected from eviction and never re-requested (its own
/// `on_show` already fired once and will not fire again just because
/// row 1 scrolled out). A count only reaches zero - and only then
/// leaves the map - once every row showing that path has hidden it.
///
/// **Review 209, round 6 (recorded, not a bug to fix here): a count can
/// stay too high.** `iced::widget::Sensor` re-arms on a key change
/// without ever sending `on_hide` for the *old* key
/// (`iced_widget-0.14.0/src/sensor.rs`, the
/// `has_popped_in && !self.key.eq(&state.last_key)` branch) - it only
/// fires a fresh `on_show` for the new one. After a filter shifts which
/// file occupies a given tree position, the old file's count here can
/// stay above its true remaining number of rows until the next
/// [`Self::retain`] call (a map rebuild or filter change) or [`Self::
/// clear`] (leaving the page) reconciles it. This fails in the *safe*
/// direction only - a stale count means extra protection against
/// eviction and one stale decode held a little longer, never a blank
/// cell - so it must **not** be "fixed" by clearing `in_view`/`near`
/// more eagerly (e.g. on every key change): that would reintroduce the
/// dangerous direction R22 exists to prevent, trading "too much held"
/// for "a still-shown file briefly unprotected or re-decoded for
/// nothing".
#[derive(Debug, Clone, Default)]
pub struct Visibility {
    in_view: HashMap<PathBuf, usize>,
    near: HashMap<PathBuf, usize>,
    last_known_size: Option<Size>,
}

impl Visibility {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_near(&mut self, path: PathBuf) {
        *self.near.entry(path).or_insert(0) += 1;
    }

    pub fn unmark_near(&mut self, path: &Path) {
        decrement_and_prune(&mut self.near, path);
    }

    pub fn mark_in_view(&mut self, path: PathBuf, size: Size) {
        self.last_known_size = Some(size);
        *self.in_view.entry(path).or_insert(0) += 1;
    }

    pub fn unmark_in_view(&mut self, path: &Path) {
        decrement_and_prune(&mut self.in_view, path);
    }

    /// The inner sensor's own `on_resize`: the path stays in view, only
    /// its size changed.
    pub fn note_resize(&mut self, size: Size) {
        self.last_known_size = Some(size);
    }

    /// The most recently reported real size of an in-view cell, if any
    /// has ever been reported - `None` only before the very first
    /// sensor fires (handoff §6.4's `side_px` source).
    pub fn last_known_size(&self) -> Option<Size> {
        self.last_known_size
    }

    /// Drops every tracked path that is not in `still_present` - called
    /// after a map rebuild or a filter change, the two points a path
    /// can disappear from the tree with no `on_hide` ever telling this
    /// struct (see the module doc comment). Drops the path's whole
    /// count, not just one - it has genuinely left the tree, at every
    /// row it might have appeared in.
    pub fn retain(&mut self, still_present: &HashSet<PathBuf>) {
        self.in_view.retain(|p, _| still_present.contains(p));
        self.near.retain(|p, _| still_present.contains(p));
    }

    /// Clears both sets entirely - called on leaving the page these
    /// cells are drawn on, or closing the dialog they belong to
    /// (handoff §6.4): their sensors simply fire again, from scratch,
    /// the moment the cells come back.
    pub fn clear(&mut self) {
        self.in_view.clear();
        self.near.clear();
    }

    /// `display_order`'s own subsequence of paths currently in view,
    /// and (separately) in the margin but not in view - both in
    /// display order, exactly what `PreviewStore::sync_wanted` wants
    /// (handoff §6.4: "in display order... the margin yields first").
    pub fn ordered(&self, display_order: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let visible: Vec<PathBuf> = display_order
            .iter()
            .filter(|path| self.in_view.contains_key(*path))
            .cloned()
            .collect();
        let margin: Vec<PathBuf> = display_order
            .iter()
            .filter(|path| self.near.contains_key(*path) && !self.in_view.contains_key(*path))
            .cloned()
            .collect();
        (visible, margin)
    }

    /// The paths currently tracked as strictly in view (count at least
    /// one) - unordered; callers that need display order want
    /// [`Self::ordered`] instead. Exposed mainly for tests (a site's
    /// own pruning, the key-change regression, the R22 shared-path
    /// regression) across crate boundaries - `PreviewStore::
    /// is_requested` cannot stand in for this, since its own eviction
    /// is budget-driven and a no-op while under budget. Returned by
    /// value (not the map itself, whose values are counts a caller has
    /// no business seeing - only whether a path is tracked at all).
    pub fn in_view(&self) -> HashSet<PathBuf> {
        self.in_view.keys().cloned().collect()
    }

    /// The paths currently tracked as near (the prefetch margin, count
    /// at least one) - unordered, and not yet filtered against
    /// `in_view` (see [`Self::ordered`] for that). Exposed for the
    /// same reason as [`Self::in_view`].
    pub fn near(&self) -> HashSet<PathBuf> {
        self.near.keys().cloned().collect()
    }
}

/// Decrements `path`'s count in `counts`, removing the entry entirely
/// once it reaches zero (review 209, R22: the path is only genuinely
/// gone once every row that showed it has hidden it). A path with no
/// entry at all - `on_hide` firing for a path `on_show` never marked,
/// which should not happen but costs nothing to tolerate - is a no-op.
fn decrement_and_prune(counts: &mut HashMap<PathBuf, usize>, path: &Path) {
    if let Some(count) = counts.get_mut(path) {
        *count = count.saturating_sub(1);
        if *count == 0 {
            counts.remove(path);
        }
    }
}

/// Wraps `content` in the two sensors [`Visibility`] expects, both keyed
/// by `path` (review 209 round 4's required key test: a tree position
/// reused for a different file must re-arm, not stay "shown" for the
/// file that used to be there).
///
/// `on_near`/`on_far` are the outer sensor's `on_show`/`on_hide`;
/// `on_in_view`/`on_out_of_view`/`on_resized` are the inner one's
/// `on_show`/`on_hide`/`on_resize`.
pub fn tracked<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    path: PathBuf,
    on_near: impl Fn(PathBuf) -> Message + 'a,
    on_far: Message,
    on_in_view: impl Fn(PathBuf, Size) -> Message + 'a,
    on_out_of_view: Message,
    on_resized: impl Fn(PathBuf, Size) -> Message + 'a,
) -> Element<'a, Message> {
    let inner_show_path = path.clone();
    let inner_resize_path = path.clone();
    let inner = Sensor::new(content)
        .key(path.clone())
        .on_show(move |size| on_in_view(inner_show_path.clone(), size))
        .on_hide(on_out_of_view)
        .on_resize(move |size| on_resized(inner_resize_path.clone(), size));

    Sensor::new(inner)
        .key(path.clone())
        .anticipate(MARGIN_ANTICIPATE_PX)
        .on_show(move |_size| on_near(path.clone()))
        .on_hide(on_far)
        .into()
}

#[cfg(test)]
mod tests;
