> **AUTHORIZED by the project owner, 2026-12-16** (*"Yes. Authorized."*),
> including the percentage score (§6.3). Written 2026-12-16 by the
> architect. **Start now.** **A fix before 0.44.0 is tagged:** T103's real-window walk
> (review 204, round 2) found that the *Similarity pairs* dialog's *Close*
> button, new in 0.44.0, is not on screen at 1280 × 720. Start from current
> `main`. One task at a time: T103 waits for this, then runs its last round on
> the new release commit.

# T104 Handoff — the *Similarity pairs* dialog keeps its *Close* button in view

## 1. Purpose

0.44.0's notes say *Similarity pairs* "now has its own *Close* button"
(T087). In a real window at 1280 × 720, with the gallery fixture's pairs, the
button is not on screen. That breaks three things:
- **a pointer user** cannot see how to close the dialog;
- **a keyboard user** who Tabs to it has focus on something they cannot see,
  against RFC 054 and the notes' "focus can be seen on every control";
- **while the search runs,** the dialog shows only "Searching for similar
  pairs…", and no *Close* at all.

Make *Close* visible in every state of the dialog, at every window size the
app allows, and prove it with a test that would have caught this.

## 2. Background

- **The capture:** T103's
  `.git-exclude/tmp/dev-worktree/.git-exclude/tmp/gui-session-20261215-220503-3626686/evidence/04-after-one-arrow.png`.
  - The pair list's scroll area runs to y = 684.
  - Below it, to the dialog's edge, there is nothing.
  - No pixel of the button's colour is in the bottom 40 rows.
- **The likely cause** (confirm it; do not take it from here):
  - `crates/ui/widgets/src/dialog/similar_pairs_dialog/view.rs` builds
    `column![status, truncation_notice, header, body, footer]`.
  - `body` is `mouse_area(scrollable(pairs_columns))`, with no height. So it
    is as tall as its content, and the footer is pushed past the dialog's
    edge.
  - `media_focus_dialog/view.rs` gives its scroll areas `.height(Fill)`, and
    its *Close* is visible in T103's captures.
- **The searching state returns early** (`self.pairs == None`), with
  `container(text(scanning_text(..)))` only. That state has no *Close*.
- **The score is shown raw.** The pair list shows `x.similarity.to_string()`
  ("0.99820745"), while the media-focus strip shows the same number as
  "99.8 %" (`similarity_badge`). This predates 0.44.0, but it sits in the
  same view and the same capture. Two forms of one number in two dialogs
  are what the owner's rule ("users must not misread") is about.
- `tab_stop_inventory.rs::similar_pairs_dialog_has_stops` says *Close* is the
  dialog's only Tab stop. Nothing checks that it is on screen.

## 3. Applicable RFC and requirements

- RFC 054 §3.3 (dialogs: *Close*, focus return) and §5 (focus visible).
- RFC 053 (the layout matrix: nothing clipped).
- The handoffs README rules: isolation; binaries only through `cargo test`,
  `cargo run` or `gui-session.sh`; the local resource rules; tests in files.

## 4. Change scope

- `crates/ui/widgets/src/dialog/similar_pairs_dialog/view.rs`:
  - *Close* in every state;
  - the list takes the room left, not its content's height;
  - the score as the strip shows it.
- If `similarity_badge` is private to the media focus dialog, move it where
  both dialogs can use it, unchanged. One function; no copy.
- Tests (§7). `CHANGELOG.md` (§8).

## 5. Explicit non-change scope

- **Opening a pair still replaces the list.** Escape from an opened pair
  closes the whole flow (T103 round 2). That is older than 0.44.0 and is
  T098's (the dialogs), not this task's.
- **Not the ring room** in the pair list. That is T095's `scroll_area` and
  T098's conversion.
- No other dialog, no snora change, no new dependency.

## 6. Required implementation

1. **The list takes the room that is left.** The footer with *Close* is
   always laid out inside the dialog, at every window size from the minimum
   to the launch size, however many pairs there are.
2. **Close while searching.** The searching state shows the same footer, with
   the same id (`CLOSE_BUTTON_ID`), so Tab reaches it and the focus return
   (to the header's *Similarity pairs* button) works from either state.
3. **The score as a percentage,** through the same function the strip uses.
   One decimal and the same spacing, so the two dialogs show "99.8 %" alike.

## 7. Required tests

In files (`tests.rs` / `tests/`), named for what they check:
- **Close on screen, with a long list.** A dialog with many pairs (more than
  fit), rendered headlessly at the minimum window size and at 1280 × 720:
  *Close*'s bounds lie inside the window and inside the dialog. Use the
  layout probe the matrix already uses. Run the test against `main`'s view
  first and show that it fails there; report the failure message.
- **Close on screen while searching:** the same check, with `pairs == None`.
- **Tab reaches Close in both states,** and it is the only stop, as
  `similar_pairs_dialog_has_stops` already says.
- **The score's text** is the strip's text for the same value (one test
  comparing the two, so they cannot drift).
- **The layout matrix:** if it has a *Similarity pairs* state, it gains a
  long-list case; if it has none, add one. Its rules (nothing clipped, Tab
  reaches every control) apply.
- **Gates,** all `--locked`, on the changed crates: `fmt --check`, `clippy
  --all-targets -D warnings`, `test`. The test-layout check. The rest is
  left to CI. The local resource rules apply: report each heavy run's
  duration and peak temperature.

## 8. Required documentation updates

`CHANGELOG.md` `[0.44.0]` → Changed: *"The *Similarity pairs* list shows each
pair's similarity as a percentage, as the media-focus strip does."* Nothing
else: the *Close* line becomes true; it does not change.

## 9. Acceptance criteria

- *Close* is inside the dialog and the window in every state, at the minimum
  and the launch size, with a long list. The tests prove it, and fail on
  today's view.
- Tab reaches *Close* in both states, and focus returns to the header button
  on close.
- One function formats the score for both dialogs.
- **A real-window capture** through `gui-session.sh`, at 1280 × 720, on
  `.git-exclude/fixtures/gallery`:
  - the list with *Close* visible;
  - *Close* focused, with its ring;
  - the searching state with *Close*.
- All gates green.

## 10. Prohibited shortcuts

- A fixed height on the list, or on the dialog. A number for the space left
  (RFC 055's coming guard would flag it).
- Hiding the list behind a second scroll area for the whole dialog, so
  *Close* scrolls away with it.
- A second copy of the percentage formatting.
- Changing the test inventory's expected stop count to make a test pass.

## 11. Module boundaries

`arama_ui_widgets::dialog` only, plus the tests in `app/src/core/tests/`.
The app's dialog host (`app/src/core/view.rs`) does not change.

## 12. Compatibility constraints

No settings, cache or message change. The dialog's `Message` enum keeps its
variants.

## 13. Security constraints

Captures: the media focus dialog's title shows a full path. Do not open a
pair in the captures, or redact it. Show no user name, home path or e-mail
address.

## 14. Known risks

- **`mouse_area` around the scrollable** may need the height too, or the
  `Fill` is lost one level up. Check the laid-out bounds; do not assume.
- **The searching state is short with a small fixture.** Capture it with
  enough files that it is on screen, or say how it was held there.

## 15. Required evidence

| Question | Level | Evidence |
|---|---|---|
| Is *Close* on screen with a long list? | headless + real UI | the test, its failure on `main`, the capture |
| Is *Close* on screen while searching? | headless + real UI | the test, the capture |
| Does focus show and return? | real UI | the capture with the ring; the existing return test |
| Is the score the same in both dialogs? | headless | the comparison test |

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point`
section:
- the commit;
- `git show <commit>`;
- full repo-relative paths, one per line, to the evidence.

Describe a capture only from what you have measured or read in it.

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
