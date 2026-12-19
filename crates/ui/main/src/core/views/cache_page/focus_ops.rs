//! T105 rework (review 206 round 2/R7): the `arama-ui-main` copy of
//! `app`'s own `core::update::focus_ops` (not reachable across the
//! crate boundary - same reason this crate already keeps its own
//! `test_support.rs`). See that module's doc comment for the full
//! account of the bug and why this particular shape of fix is the
//! right one; summarized here:
//!
//! A control that disables itself and is re-enabled again by a later,
//! separate `update` call can have its own stale `is_focused` survive
//! the whole cycle unexamined - `Control::operate`
//! (`snora-interaction-0.69.0/src/control.rs`) only reports a control
//! to a focus operation while it has a handler, so a disabled control
//! is never visited to clear it, and the self-heal check inside
//! `Control::update` needs a real `Event` delivered while still
//! disabled, which a fast-enough background task can outrun entirely.
//! This is a bug in snora-interaction itself (confirmed unchanged in
//! 0.72.0 too; the snora team's own letter,
//! `.git-exclude/upstream/snora/receive/0.72.0/snora-0.72.0-to-arama-stale-focus-2026-12-19.md`,
//! endorses this exact workaround), not arama's - removable once a
//! snora release ships the fix (the release notes will say which one,
//! to be named here once known).
//!
//! `Refresh` (this crate's *Cache page*) hits exactly the same pattern
//! *Prune* does (`app`'s own `update::cache`): it issues an explicit
//! `focus(FILTER_INPUT_ID)` call at press time, in the same `update`
//! that disables it (`Internal::RefreshPressed`), and is re-enabled
//! later by `Internal::RowsLoaded`, a separate `update` call entirely.

use iced::Rectangle;
use iced::Task;
use iced::advanced::widget::operate;
use iced::advanced::widget::operation::{Focusable, Operation};
use iced::widget::Id;

use super::message::Message;

struct UnfocusById {
    target: Id,
}

impl<T> Operation<T> for UnfocusById {
    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if id == Some(&self.target) {
            state.unfocus();
        }
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }
}

/// Unfocuses exactly the focusable widget with `target`, touching
/// nothing else.
pub(super) fn unfocus_stale(target: impl Into<Id>) -> Task<Message> {
    operate(UnfocusById {
        target: target.into(),
    })
}
