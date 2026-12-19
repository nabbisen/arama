//! T105 rework (review 206 round 2/R7, moved here whole in round 4/R13):
//! a workaround for a bug in snora-interaction itself, not arama's -
//! confirmed against `snora-interaction-0.69.0/src/control.rs`
//! (unchanged in 0.72.0 too; the snora team's own letter confirming
//! this,
//! `.git-exclude/upstream/snora/receive/0.72.0/snora-0.72.0-to-arama-stale-focus-2026-12-19.md`,
//! endorses exactly the workaround below), and shared by every control
//! in the app this bug reaches - which is why it lives here, in
//! `arama-ui-main`, rather than duplicated once per crate that needs it
//! (`app` already depends on `arama-ui-main`, so one copy here is
//! reachable from both).
//!
//! **The bug.** `Control::operate` only reports a control to a focus
//! operation while it has a handler (`if self.on_press.is_some() { ..
//! operation.focusable(..) }`) - a disabled control is skipped
//! entirely. A disabled control's own stale `is_focused` is cleared
//! only by `Control::update`'s own explicit self-heal check (`if
//! !enabled && state.is_focused { .. }`), which needs a real `Event`
//! dispatched to the tree *while the control is still disabled*. A
//! control that disables itself and is re-enabled again by a later,
//! separate `update` call (a background task's own completion, not the
//! same `update` as the press) can have that completion arrive before
//! any such `Event` ever lands - nothing ever clears the stale flag,
//! and it survives, unexamined, into the re-enabled frame.
//!
//! **Why this matters here specifically.** Every control this applies
//! to (*Prune*, *Refresh*, *Select ffmpeg folder*'s Accepted path)
//! already issues an explicit `focus(successor)` call *at press time*,
//! in the same `update` that disables it - the generic `iced::widget::
//! operation::focus` operation this returns unfocuses every *other*
//! focusable it actually visits, but it cannot visit a control
//! `operate()` never reports, so the pressed control's own stale flag
//! survives that call untouched. Once the control re-enables, it is
//! visited again, normally - but with nothing having ever cleared the
//! leftover flag, it now shows focused *too*, right alongside the
//! explicit successor - two controls focused at once.
//!
//! **The fix: [`unfocus_stale`].** In the `update` that re-enables such
//! a control (once its true, settled, re-enabled state is known), clear
//! *that control's own* stale focus by its id, rather than moving focus
//! anywhere else. Wherever focus legitimately is (the explicit successor
//! from the original press, or wherever the user has since gone) is
//! left completely untouched: unlike `iced::widget::operation::focus`
//! (which also unfocuses every other visited control) and unlike
//! `iced::widget::operation::focusable::unfocus` (which unconditionally
//! unfocuses *every* visited focusable), this operation only ever
//! touches the one id named.
//!
//! **[`focus_if_unclaimed`] (review 206 round 4/R11).** *Select ffmpeg
//! folder*'s Accepted path needs more than `unfocus_stale` alone: the
//! notes promise focus returns to the button once the picker closes, so
//! once the stale flag is cleared, the button should be focused again -
//! but *only* if nothing else has since claimed focus (the user may have
//! moved on while the async candidate check ran). This counts the
//! currently-focused widgets in one traversal, then - only if none was
//! found - chains into a second traversal that focuses the named target.
//! This mirrors the two-phase "count, then decide" shape `iced_core`'s
//! own `focusable::focus_next`/`focus_previous` use internally
//! (`operation::then(focusable::count(), |count| ..)`), but builds the
//! `Outcome::Chain` directly rather than calling `operation::then`
//! itself: `then`'s own second argument is a bare `fn(A) -> O` function
//! pointer, which cannot capture `target`, a runtime value - stated here
//! plainly rather than silently claiming to call an API this code does
//! not actually call.
//!
//! **Removable once snora ships a fix.** The snora team's letter above
//! endorses this workaround and says a fix is coming, but does not yet
//! name which release - the comment at each call site is to name that
//! release once it is known, and then remove the workaround.

use iced::Rectangle;
use iced::Task;
use iced::advanced::widget::operate;
use iced::advanced::widget::operation::focusable::{self, Count, Focusable};
use iced::advanced::widget::operation::{Operation, Outcome};
use iced::widget::Id;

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
/// nothing else - see this module's own doc comment for why neither of
/// iced's own two focus operations fits.
pub fn unfocus_stale<T: Send + 'static>(target: impl Into<Id>) -> Task<T> {
    operate(UnfocusById {
        target: target.into(),
    })
}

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
