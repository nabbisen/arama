//! T100 (RFC 055 §6 Q5, handoff §6.1/§7) / review 201 R1: the one
//! `CacheActivity` state, every (from, to) pair over its 4 variants for
//! starting an activity, table-driven so a future 5th variant forces a
//! decision here rather than silently defaulting one way. Review 201
//! R1 grows this with the three typed endings
//! (`finish_indexing`/`finish_pruning`/`finish_deleting`), which
//! replaced the old one-size-fits-all `finish()` - each now succeeds
//! only from its own matching state, and `finish_indexing` only for
//! the run that is current. Pure logic, no disk I/O, no `App` needed.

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
        Kind::Indexing => CacheActivity::Indexing {
            path: path(),
            run: 0,
        },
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

/// Attempts the one *starting* transition that targets `to`, using the
/// real production methods (`begin_indexing`/`begin_pruning`/
/// `begin_deleting`) - never a parallel reimplementation, so this test
/// actually exercises the code every call site uses. `begin_indexing`
/// always starts run `0` here; the typed-ending tests below are what
/// cover run identity.
fn attempt_begin(activity: &mut CacheActivity, to: Kind) -> Result<(), ActivityRefused> {
    match to {
        Kind::Idle => panic!("Idle is never a *starting* transition's target"),
        Kind::Indexing => activity.begin_indexing(path(), 0),
        Kind::Pruning => activity.begin_pruning(),
        Kind::Deleting => activity.begin_deleting(),
    }
}

/// handoff §6.1: `Idle` may start any of the three; `Indexing ->
/// Indexing` is the one allowed same-state transition (RFC 047's
/// single-task rule - a new run replaces the one in flight). Every
/// other starting pair, same-state or not, is refused.
#[test]
fn every_starting_pair_matches_the_spec() {
    use Kind::*;

    let table: [(Kind, Kind, bool); 12] = [
        (Idle, Indexing, true),
        (Idle, Pruning, true),
        (Idle, Deleting, true),
        (Indexing, Indexing, true),
        (Indexing, Pruning, false),
        (Indexing, Deleting, false),
        (Pruning, Indexing, false),
        (Pruning, Pruning, false),
        (Pruning, Deleting, false),
        (Deleting, Indexing, false),
        (Deleting, Pruning, false),
        (Deleting, Deleting, false),
    ];

    for (from, to, allowed) in table {
        let mut activity = from_kind(from);
        let result = attempt_begin(&mut activity, to);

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

/// Review 201 R1: the three typed endings - each succeeds only from
/// its own matching state, refused from every other state (including
/// the other two busy states and `Idle` itself). This is the table
/// `finish()` never had: its one-size-fits-all "any busy state ->
/// Idle" let `Pruning`'s own completion end a `Deleting` run, or
/// (R1's actual bug) a stale `Indexing` completion end whatever run
/// happened to be current.
///
/// `finish_indexing` is tried with run `0` throughout, matching
/// `from_kind`'s own `Indexing { run: 0, .. }` - so when `from` is
/// `Indexing`, this is "the current run" (its own dedicated test,
/// `finish_indexing_matches_the_current_run_only`, covers "another
/// run").
/// (ending name, the one state it may end, the attempt itself).
type TypedEnding = (
    &'static str,
    Kind,
    fn(&mut CacheActivity) -> Result<(), ActivityRefused>,
);

#[test]
fn every_typed_ending_succeeds_only_from_its_own_state() {
    use Kind::*;

    let endings: [TypedEnding; 3] = [
        ("finish_indexing", Indexing, |a| a.finish_indexing(0)),
        ("finish_pruning", Pruning, |a| a.finish_pruning()),
        ("finish_deleting", Deleting, |a| a.finish_deleting()),
    ];

    for (name, matching_state, ending) in endings {
        for from in [Idle, Indexing, Pruning, Deleting] {
            let expected_match = from == matching_state;
            let mut activity = from_kind(from);
            let result = ending(&mut activity);

            assert_eq!(
                result.is_ok(),
                expected_match,
                "{name} from {from:?} must be {}",
                if expected_match { "allowed" } else { "refused" }
            );

            if expected_match {
                assert_eq!(
                    activity,
                    CacheActivity::Idle,
                    "{name} from {from:?}: an allowed ending must actually return to Idle"
                );
            } else {
                assert_eq!(
                    kind_of(&activity),
                    from,
                    "{name} from {from:?}: a refusal must leave the state exactly as it was"
                );
            }
        }
    }
}

/// Review 201 R1's own addition: `finish_indexing` succeeds for the
/// run that is current, and is refused - leaving the state completely
/// untouched - for any other run. This is the direct unit-level
/// counterpart of the stale-completion tests in
/// `app/src/core/tests/stale_cache_completions_are_dropped.rs`, which
/// exercise the same guarantee through the real `App::update` path.
#[test]
fn finish_indexing_matches_the_current_run_only() {
    let mut activity = CacheActivity::Indexing {
        path: path(),
        run: 7,
    };

    assert_eq!(
        activity.finish_indexing(3),
        Err(ActivityRefused),
        "a non-current run must be refused"
    );
    assert_eq!(
        activity,
        CacheActivity::Indexing {
            path: path(),
            run: 7
        },
        "a refused finish_indexing must leave the state completely untouched"
    );

    assert_eq!(
        activity.finish_indexing(7),
        Ok(()),
        "the current run must be accepted"
    );
    assert_eq!(activity, CacheActivity::Idle);
}

/// The one same-state exception isn't just "returns Ok" - it must
/// really replace the path (and the run), the exact behaviour RFC
/// 047's single-task rule asks for (a new run replaces the one in
/// flight, not merges with or ignores it).
#[test]
fn indexing_to_indexing_replaces_the_path_and_run_not_just_the_variant() {
    let mut activity = CacheActivity::Indexing {
        path: PathBuf::from("/tmp/t100-old-run"),
        run: 1,
    };
    let new_path = PathBuf::from("/tmp/t100-new-run");

    assert!(activity.begin_indexing(new_path.clone(), 2).is_ok());

    assert_eq!(
        activity,
        CacheActivity::Indexing {
            path: new_path,
            run: 2
        }
    );
}

/// `is_idle`/`indexing_path`/`current_indexing_run`/
/// `is_current_indexing_run` are what every view-derivation in
/// `view.rs`, and R1's own staleness checks, are built on - confirmed
/// directly against all 4 variants.
#[test]
fn is_idle_and_indexing_path_read_correctly_for_every_variant() {
    assert!(CacheActivity::Idle.is_idle());
    assert_eq!(CacheActivity::Idle.indexing_path(), None);
    assert_eq!(CacheActivity::Idle.current_indexing_run(), None);
    assert!(!CacheActivity::Idle.is_current_indexing_run(0));

    let indexing = CacheActivity::Indexing {
        path: path(),
        run: 5,
    };
    assert!(!indexing.is_idle());
    assert_eq!(indexing.indexing_path(), Some(path().as_path()));
    assert_eq!(indexing.current_indexing_run(), Some(5));
    assert!(indexing.is_current_indexing_run(5));
    assert!(!indexing.is_current_indexing_run(6));

    assert!(!CacheActivity::Pruning.is_idle());
    assert_eq!(CacheActivity::Pruning.indexing_path(), None);
    assert_eq!(CacheActivity::Pruning.current_indexing_run(), None);
    assert!(!CacheActivity::Pruning.is_current_indexing_run(5));

    assert!(!CacheActivity::Deleting.is_idle());
    assert_eq!(CacheActivity::Deleting.indexing_path(), None);
    assert_eq!(CacheActivity::Deleting.current_indexing_run(), None);
    assert!(!CacheActivity::Deleting.is_current_indexing_run(5));
}
