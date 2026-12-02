//! T100 (RFC 055 §6 Q5, handoff §6.1/§7): the one `CacheActivity` state,
//! every (from, to) pair over its 4 variants, table-driven so a future
//! 5th variant forces a decision here rather than silently defaulting
//! one way. Pure logic, no disk I/O, no `App` needed.

use super::super::{ActivityRefused, CacheActivity};
use std::path::PathBuf;

fn path() -> PathBuf {
    PathBuf::from("/tmp/t100-cache-activity-table")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Idle,
    Indexing,
    Pruning,
    Deleting,
}

fn from_kind(kind: Kind) -> CacheActivity {
    match kind {
        Kind::Idle => CacheActivity::Idle,
        Kind::Indexing => CacheActivity::Indexing { path: path() },
        Kind::Pruning => CacheActivity::Pruning,
        Kind::Deleting => CacheActivity::Deleting,
    }
}

fn kind_of(activity: &CacheActivity) -> Kind {
    match activity {
        CacheActivity::Idle => Kind::Idle,
        CacheActivity::Indexing { .. } => Kind::Indexing,
        CacheActivity::Pruning => Kind::Pruning,
        CacheActivity::Deleting => Kind::Deleting,
    }
}

/// Attempts the one transition that targets `to`, using the real
/// production methods (`begin_indexing`/`begin_pruning`/
/// `begin_deleting`/`finish`) - never a parallel reimplementation, so
/// this test actually exercises the code every call site uses.
fn attempt(activity: &mut CacheActivity, to: Kind) -> Result<(), ActivityRefused> {
    match to {
        Kind::Idle => activity.finish(),
        Kind::Indexing => activity.begin_indexing(path()),
        Kind::Pruning => activity.begin_pruning(),
        Kind::Deleting => activity.begin_deleting(),
    }
}

/// handoff §6.1: `Idle` may start any of the three; any of them may
/// return to `Idle`; `Indexing -> Indexing` is the one allowed
/// same-state transition (RFC 047's single-task rule - a new run
/// replaces the one in flight). Every other pair, same-state or not,
/// is refused.
#[test]
fn every_transition_pair_matches_the_spec() {
    use Kind::*;

    let table: [(Kind, Kind, bool); 16] = [
        (Idle, Idle, false),
        (Idle, Indexing, true),
        (Idle, Pruning, true),
        (Idle, Deleting, true),
        (Indexing, Idle, true),
        (Indexing, Indexing, true),
        (Indexing, Pruning, false),
        (Indexing, Deleting, false),
        (Pruning, Idle, true),
        (Pruning, Indexing, false),
        (Pruning, Pruning, false),
        (Pruning, Deleting, false),
        (Deleting, Idle, true),
        (Deleting, Indexing, false),
        (Deleting, Pruning, false),
        (Deleting, Deleting, false),
    ];

    for (from, to, allowed) in table {
        let mut activity = from_kind(from);
        let result = attempt(&mut activity, to);

        assert_eq!(
            result.is_ok(),
            allowed,
            "{from:?} -> {to:?} must be {}",
            if allowed { "allowed" } else { "refused" }
        );

        let ended_kind = kind_of(&activity);
        if allowed {
            assert_eq!(
                ended_kind, to,
                "{from:?} -> {to:?}: an allowed transition must actually move the state"
            );
        } else {
            assert_eq!(
                ended_kind, from,
                "{from:?} -> {to:?}: a refusal must leave the state exactly as it was"
            );
        }
    }
}

/// The one same-state exception isn't just "returns Ok" - it must
/// really replace the path, the exact behaviour RFC 047's single-task
/// rule asks for (a new run replaces the one in flight, not merges
/// with or ignores it).
#[test]
fn indexing_to_indexing_replaces_the_path_not_just_the_variant() {
    let mut activity = CacheActivity::Indexing {
        path: PathBuf::from("/tmp/t100-old-run"),
    };
    let new_path = PathBuf::from("/tmp/t100-new-run");

    assert!(activity.begin_indexing(new_path.clone()).is_ok());

    assert_eq!(activity, CacheActivity::Indexing { path: new_path });
}

/// `is_idle`/`indexing_path` are what every view-derivation in `view.rs`
/// is built on - confirmed directly against all 4 variants.
#[test]
fn is_idle_and_indexing_path_read_correctly_for_every_variant() {
    assert!(CacheActivity::Idle.is_idle());
    assert_eq!(CacheActivity::Idle.indexing_path(), None);

    let indexing = CacheActivity::Indexing { path: path() };
    assert!(!indexing.is_idle());
    assert_eq!(indexing.indexing_path(), Some(path().as_path()));

    assert!(!CacheActivity::Pruning.is_idle());
    assert_eq!(CacheActivity::Pruning.indexing_path(), None);

    assert!(!CacheActivity::Deleting.is_idle());
    assert_eq!(CacheActivity::Deleting.indexing_path(), None);
}
