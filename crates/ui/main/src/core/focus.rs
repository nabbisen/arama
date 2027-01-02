//! T108 (snora 0.77): what is left of T105's stale-focus workaround,
//! after snora 0.75 fixed the bug it worked around.
//!
//! **The bug, and the fix.** `Control::operate` only reports a control
//! to a focus operation while it has a handler (`if self.on_press.
//! is_some() { .. operation.focusable(..) }`) - a disabled control was
//! skipped entirely, so a control that disabled itself and was
//! re-enabled by a later, separate `update` call (a background task's
//! own completion, not the same `update` as the press) could keep a
//! stale `is_focused` that nothing ever cleared, and show focused again
//! once re-enabled - right alongside wherever focus had legitimately
//! gone since. From snora 0.75, a disabled control lets go of focus as
//! soon as it is rebuilt with no handler (RFC-157), so there is no
//! stale flag left for a later `update` to find. arama's own
//! `unfocus_stale` operation, which cleared that flag by id, is gone;
//! see T108's handoff and CHANGELOG for where it was removed.
//!
//! **[`focus_if_unclaimed`] stays (review 206 round 4/R11; T108 §6.3).**
//! *Select ffmpeg folder*'s Accepted path needs more than snora's own
//! fix: the notes promise focus returns to the button once the picker
//! closes, and snora does not give focus back on enabling, by design -
//! only arama knows that promise exists, so arama still has to keep it.
//! This focuses the button again, but *only* if nothing else has since
//! claimed focus (the user may have moved on while the async candidate
//! check ran): it counts the currently-focused widgets in one
//! traversal, then - only if none was found - chains into a second
//! traversal that focuses the named target. This mirrors the two-phase
//! "count, then decide" shape `iced_core`'s own `focusable::focus_next`/
//! `focus_previous` use internally (`operation::then(focusable::
//! count(), |count| ..)`), but builds the `Outcome::Chain` directly
//! rather than calling `operation::then` itself: `then`'s own second
//! argument is a bare `fn(A) -> O` function pointer, which cannot
//! capture `target`, a runtime value - stated here plainly rather than
//! silently claiming to call an API this code does not actually call.

use iced::Rectangle;
use iced::Task;
use iced::advanced::widget::operate;
use iced::advanced::widget::operation::focusable::{self, Count, Focusable};
use iced::advanced::widget::operation::{Operation, Outcome};
use iced::widget::Id;

struct FocusIfUnclaimed {
    target: Id,
    count: Count,
}

impl<T: 'static> Operation<T> for FocusIfUnclaimed {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.count.focused = Some(self.count.total);
        }
        self.count.total += 1;
    }

    fn finish(&self) -> Outcome<T> {
        if self.count.focused.is_none() {
            Outcome::Chain(Box::new(focusable::focus(self.target.clone())))
        } else {
            Outcome::None
        }
    }
}

/// Focuses `target`, but only if nothing currently holds focus - see
/// this module's own doc comment for why this is one operation (count,
/// then decide), not two sequential ones that would race each other.
pub fn focus_if_unclaimed<T: Send + 'static>(target: impl Into<Id>) -> Task<T> {
    operate(FocusIfUnclaimed {
        target: target.into(),
        count: Count::default(),
    })
}
