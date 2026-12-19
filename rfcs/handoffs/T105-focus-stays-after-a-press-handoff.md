> **AWAITING AUTHORIZATION by the project owner.** Written 2026-12-19 by the
> architect. Do not start until this banner says AUTHORIZED. **A fix before
> 0.44.0 is tagged:** T103's real-window walk (review 204, round 3) found that
> Enter on the Explorer's folder-tree button leaves nothing focused, against
> the notes' "Focus stays where you leave it". Start from current `main`. One
> task at a time: T103 waits for this, then runs its last round on the new
> release commit.

# T105 Handoff — focus stays on a button after a press that changes the controls around it

## 1. Purpose

0.44.0's notes say "**Focus stays where you leave it.**" In a real window,
Enter on the Explorer's folder-tree button (the one beside the folder field)
opens the tree, and then **nothing is focused**. The ring is gone, and a
second Enter does nothing, so the tree cannot be closed again from the
keyboard without Tab-hunting from nowhere.

The cause is a rule of snora's, and it applies to more than this button. Find
every control in arama that the rule catches, fix each one in the way snora
prescribes, and prove each with a test that would have caught it.

## 2. Background

- **The captures** (T103 round 3, at 1280 × 720):
  - `.git-exclude/tmp/dev-worktree/.git-exclude/tmp/gui-session-20261219-105341-877110/evidence/00-sidebar-toggle-focused.png`:
    the button has its ring (`#1d4ed8` at x = 79–80, y = 50).
  - `.git-exclude/tmp/dev-worktree/.git-exclude/tmp/gui-session-20261219-105341-877110/evidence/01-sidebar-toggled.png`:
    after Enter, the tree is open, and there is no ring anywhere (x = 79–80 is
    page colour).
  - `.git-exclude/tmp/dev-worktree/.git-exclude/tmp/gui-session-20261219-105341-877110/evidence/02-sidebar-toggled-back.png`:
    after a second Enter, nothing changed.
- **The rule** (snora 0.69, `Control::keeps_focus`'s own documentation):
  "Without this, a press that changes how many controls follow leaves
  **nothing** focused (RFC-120): snora cannot tell a disclosure, which stays,
  from a replacement, which goes."
  - A **disclosure** (the control stays, and controls appear or go after it)
    declares `.keeps_focus(id)`.
  - A **replacement** (the control goes, or cannot take focus any more) is
    not declared; the app focuses the control that takes its place, by id, in
    the same `update`.
  - A disabled control is not a focus target, so `keeps_focus` does nothing
    for a control that disables itself.
- **What arama does today:**
  - The Settings tab buttons declare `keeps_focus`
    (`crates/ui/widgets/src/dialog/settings_dialog/view.rs`), and
    `app/src/core/tests/focus_continuity_after_activation.rs` proves it.
  - The folder-tree button (`app/src/core/view.rs`, the `toggle` in the
    Explorer body) declares nothing and has no id. Opening the tree adds the
    tree's own Tab stop after it, so focus is dropped.
- **Likely others** (from the code; confirm each, do not take it from here):
  - *Sub dir depth* (`crates/ui/widgets/src/dialog/settings_dialog/tab/general_settings/view.rs`,
    the two arrows, limit 0 to 2):
    - ↑ at 0 enables ↓, which adds a Tab stop: a disclosure.
    - ↑ at 1 disables ↑ itself: a replacement.
    - ↓ at 1 disables ↓ itself: a replacement.
  - The gallery filter's ✕ (`crates/ui/main/src/core/views/gallery/view.rs`,
    `on_press_maybe(filter_active.then_some(..))`): clearing the filter
    disables ✕ itself, a replacement.
- **Not affected, from the captures:** *Cache this dir* and *Prune* keep their
  rings (`.git-exclude/tmp/dev-worktree/.git-exclude/tmp/gui-session-20261219-110422-960574/evidence/02-cache-this-dir-after-settle-redacted.png`,
  `07-prune-result-redacted.png`). Their rows change later, in another
  `update`, not in the press's own. The audit (§6.2) still lists them.

## 3. Applicable RFC and requirements

- RFC 054 §3.3 (focus stays and returns) and §5 (focus visible).
- snora 0.69's `Control::keeps_focus` contract, quoted in §2. arama is on
  snora 0.69; T102 (0.72) comes after this, not before.
- The handoffs README rules: isolation; binaries only through `cargo test`,
  `cargo run` or `gui-session.sh`; the local resource rules; tests in files.

## 4. Change scope

- `app/src/core/view.rs`: the folder-tree button gets an id and declares
  `keeps_focus`.
- Each other control the audit (§6.2) finds: the declaration, or a focus task
  in the `update` that handles its press, in that control's own crate.
- Tests (§7). `CHANGELOG.md` (§8).

## 5. Explicit non-change scope

- **No snora change, no snora upgrade.** T102 moves to 0.72 later.
- **Not the tree's own keys,** not where F6 lands (RFC 054 says the region's
  first control; that is as specified), not the Settings page's layout
  (T096).
- **Not the dialogs' focus return.** It is explicit already (`app/src/core/update/component.rs`)
  and T103 checked it.
- No new dependency. No change to any control's look.

## 6. Required implementation

1. **The folder-tree button keeps focus.** One id, named for the button (not
   its place), declared with `keeps_focus`. Enter opens the tree with the
   ring still on the button; Enter again closes it, the ring still there.
2. **Audit every control that can take focus.**
   - Take the list from the tab-stop inventory
     (`app/src/core/tests/tab_stop_inventory.rs`), page by page and dialog by
     dialog.
   - For each, record whether its press, **in the same `update`**, adds or
     removes Tab stops, or disables the control itself. Put the table in the
     package: control, file, what the press changes, disclosure /
     replacement / neither, fix.
3. **Fix each one the way snora prescribes:**
   - a disclosure declares `keeps_focus(id)`;
   - a replacement focuses its successor by id, in the same `update`:
     - the filter's ✕ → the filter field;
     - *Sub dir depth* ↑ when it reaches the limit → ↓; ↓ when it reaches 0
       → ↑;
     - any other replacement the audit finds: **propose** the successor in
       the package, do not decide it alone. Until I answer, leave it as it
       is and list it.
   - A control that is both (*Sub dir depth* ↑ at 0 discloses ↓; at 1 it
     disables itself) gets both.
4. **Ids are unique in the window** (snora: two targets with one id focus
   nothing). Check against the ids that exist.

## 7. Required tests

In files (`tests.rs` / `tests/`), named for what they check, using the
harness `focus_continuity_after_activation.rs` already uses (focus read after
the next frame, nothing applied by hand):
- **The folder-tree button:** Enter → the tree is open and the button has
  focus; Enter again → the tree is closed and the button has focus. Run it
  against `main`'s view first and show that it fails there; report the
  failure message.
- **One test for each control §6.3 fixes,** each failing on `main` the same
  way, with the failure reported.
- **The existing tests stay green unchanged,** the tab-stop inventory's
  counts included.
- **Gates,** all `--locked`, on the changed crates: `fmt --check`, `clippy
  --all-targets -D warnings`, `test`. The test-layout check. The rest is
  left to CI. The local resource rules apply: report each heavy run's
  duration and peak temperature.

## 8. Required documentation updates

`CHANGELOG.md` `[0.44.0]`, under *Focus stays where you leave it*: name what
the fix makes true, as the existing line names the side-bar items and the
Settings tabs. For example: *"After Enter on a side-bar item, a Settings tab
or the folder-tree button, focus stays on it, and Tab continues from it."*
Propose the exact words for any other control fixed; I settle them in the
review. Nothing in `[Unreleased]`: this ships in 0.44.0.

## 9. Acceptance criteria

- Enter on the folder-tree button leaves focus on it, opening and closing.
- Every control in the audit is either unaffected or fixed, or listed with a
  proposed successor.
- Each fix has a test that fails on `main` and passes now.
- **A real-window capture** through `gui-session.sh`, at 1280 × 720:
  - the folder-tree button focused; after Enter (tree open, ring on the
    button); after a second Enter (tree closed, ring on the button);
  - *Sub dir depth* ↑ from 0, from 1, and ↓ from 1, ring after each;
  - the filter's ✕ after Enter, with focus in the filter field.
- All gates green.

## 10. Prohibited shortcuts

- Focusing a control by its place in Tab order, or by counting Tabs.
- An id named for a position ("header-button-2").
- `keeps_focus` on a control that disables itself (it has no effect, and it
  hides the case).
- Changing a test inventory's expected count to make a test pass.
- A `focus` task fired from `view`, or on every frame.

## 11. Module boundaries

The folder-tree button is the app's (`app/src/core/view.rs`). Each other fix
stays in the crate that builds the control: `arama_ui_widgets` for Settings,
`arama_ui_main` for the gallery. Ids are public constants of the type that
owns the control, as `SimilarPairsDialog::CLOSE_BUTTON_ID` is.

## 12. Compatibility constraints

No settings, cache or message change. Each `Message` enum keeps its variants.

## 13. Security constraints

Captures show no user name, home path or e-mail address. The Explorer's
folder field and the tree show paths: use a relative path under
`.git-exclude/tmp/`, or redact.

## 14. Known risks

- **The tree's expand task** (`handle_toggle_aside` → `Aside::expand_to`)
  runs after the press. Check that it does not take focus itself.
- **The button's look changes** with its state (`primary` / `ghost`, two
  icons). Check the ring is drawn in both.
- **A disabled ↑ or ↓** is not a Tab stop. The inventory counts at depth 0,
  1 and 2 must stay as they are.

## 15. Required evidence

| Question | Level | Evidence |
|---|---|---|
| Does the folder-tree button keep focus, opening and closing? | headless + real UI | the test, its failure on `main`, the captures |
| Which other controls drop focus on a press? | code + headless | the audit table, one test per fix, each failing on `main` |
| Where does focus go when a control disables itself? | headless + real UI | the tests; the *Sub dir depth* and ✕ captures |

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point`
section:
- the commit;
- `git show <commit>`;
- full repo-relative paths, one per line, to the evidence.

Describe a capture only from what you have measured or read in it. Before
each `gui-session.sh` launch, run `niri msg -j focused-window` and keep its
output as a file in the package's evidence; if it is `null`, do not launch.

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
