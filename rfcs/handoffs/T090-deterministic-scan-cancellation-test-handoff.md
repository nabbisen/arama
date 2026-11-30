> **Local machine resource rules (2026-11-30, revised the same day to the owner's
> rules file):** the handoffs README's rule supersedes this handoff's test and
> gate lists. Every heavy run goes through `scripts/guarded-run.sh`. Locally:
> fmt, clippy and tests **of the changed crates only**: no full workspace suite
> and no `cargo +1.94` build, since CI runs both on the architect's pull request.
> Work in the one long-lived `.git-exclude/tmp/dev-worktree`. Report each heavy
> pass's duration and peak temperature. **New or changed tests go in their own
> `tests.rs` files**, never an inline `#[test]` module. T086, T090 and T091 run
> one after another.

> **AMENDED 2026-11-30 by the architect, before delivery:** §7 no longer asks for
> 1,000 runs beside a full `cargo test --workspace`. That was a deliberate CPU
> stress test, and the owner has asked that local work respect the machine's CPU
> budget and heat. Run the 20-run check with nothing else running.

> **AUTHORIZED 2026-11-30 — owner:** *"Authorized."* Written 2026-11-30 by the
> architect, from review 193.
>
> **Independent of every other open task.** Small.

# T090 Handoff — the pair-scan cancellation test is deterministic

## 1. Purpose

Make
`pipeline::score::similarity::image::tests::cancelling_once_progress_is_observed_stops_short_of_the_full_scan`
deterministic. It fails at random under a loaded `cargo test`, so CI can go red
on `main` for no reason.

## 2. Background

- **Observed** in T088's rework run (review 193): the first full
  `cargo test --workspace` failed it ("expected the scan to stop before every row
  was compared, got all 400"); it passed alone, and on a re-run.
- **Cause** (`crates/ai/src/pipeline/score/similarity/image.rs:201`): a second
  thread spins until `ScanControl::snapshot().0 > 0` and then cancels. A scan of
  400 two-number rows takes microseconds. If the scheduler does not run the
  spinning thread before the scan ends, which happens readily under the
  parallel test harness, nothing is cancelled. Its comment calls this *"a
  deterministic trigger, not a sleep"*. It is a thread race.
- `ScanControl` (`crates/ai/src/pipeline/score/similarity/scan_control.rs`)
  holds an `AtomicBool` cancel flag and progress counters. `find_similar_pairs`
  checks the flag per row.

## 3. Applicable RFC and requirements

[RFC 047](../done/047-indexing-cancellation.md) §3.3 (the pair scan can be
cancelled and reports progress), review 161 #5 (no sleep-based tests). The
handoffs README rules.

## 4. Change scope

- `crates/ai/src/pipeline/score/similarity/image.rs` (the test)
- `crates/ai/src/pipeline/score/similarity/scan_control.rs`, only for a
  `#[cfg(test)]` hook if §6 needs one

## 5. Explicit non-change scope

The scan's production behaviour, its per-row check, its counters. Any other
test.

## 6. Required implementation

Make the cancellation happen **at a known row, in the scanning thread itself**,
so there is no second thread to schedule. For example, a `#[cfg(test)]` way to
create a `ScanControl` that cancels itself once `compared` reaches *k*. Then
assert exactly what follows from the per-row check: the scan stops with
`compared == k` (or the exact value the check implies; state it), and the pairs
from the compared rows are correct.

Keep the existing property (*cancellation stops short, and does not corrupt what
was compared*). Remove the spinning thread.

## 7. Required tests

- The rewritten test passes **20 times in a row**:
  `cargo test -p arama-ai --locked --lib cancelling_once` in a loop, **with
  nothing else running**. Determinism comes from the design (no second thread),
  not from the loop; the loop is only a sanity check. **No load generator, and
  nothing in parallel** (amended 2026-11-30, see the banner).
- Gates, all `--locked`, tests isolated.

## 8. Required documentation updates

None (the test's own comment, corrected).

## 9. Acceptance criteria

- No thread and no timing in the test; the stopping row is fixed.
- The 20-run loop passes.
- Gates green.

## 10. Prohibited shortcuts

- Raising `n`, adding sleeps, or retrying the test.
- `#[ignore]`.
- A production hook that is not `#[cfg(test)]`.

## 11. Module boundaries

`arama-ai`'s similarity module, test code only.

## 12. Compatibility constraints

None.

## 13. Security constraints

None.

## 14. Known risks

None beyond the hook staying test-only.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Is it deterministic? | source + machine | no thread or timing in the test; the 20-run loop |
| Anything regressed? | machine | the gates |

### 15.2 Deliverables

One commit on a branch rebased onto `origin/main` (not merged into `main`), and
the rows above.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point` section:
the branch, the commit, the `git show` command, and full repo-relative paths,
one per line. You cannot push: the architect pushes.

## 17. Handoff checklist

| Required item | Covered in |
|---|---|
| Task title | Heading |
| Purpose | §1 |
| Background | §2 |
| Applicable RFC and requirements | §3 |
| Change scope | §4 |
| Explicit non-change scope | §5 |
| Required implementation | §6 |
| Required tests | §7 |
| Required documentation updates | §8 |
| Acceptance criteria | §9 |
| Prohibited shortcuts | §10 |
| Relevant code or module boundaries | §11 |
| Compatibility constraints | §12 |
| Security constraints | §13 |
| Known risks | §14 |
| Required evidence | §15 |
| Required review-request format | §16 |
