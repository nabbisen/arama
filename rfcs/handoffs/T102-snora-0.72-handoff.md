> **AWAITING THE PROJECT OWNER'S AUTHORIZATION.** Written by the architect,
> 2026-12-15, after snora 0.72.0 was released (its letter:
> `.git-exclude/upstream/snora/receive/0.72.0/snora-0.72.0-to-app-teams-release-news.md`).
> The owner's *"Proceed on the T102."* asked for this handoff; the banner will
> say when it is authorized. **§6.5 is a decision for the owner**, named
> separately so it can be authorized or struck on its own.
>
> **When to start:** first task of 0.45.0, after 0.44.0 is tagged (T101, then
> the 0.44.0 release candidate). Start from current `main`. One task at a
> time. **T095 starts after this one**, so the layout foundation is measured
> on the snora arama will keep.

# T102 Handoff — snora 0.72: toasts that keep their own time, focus that follows the reader's control, and text size that grows the targets too

## 1. Purpose

Move arama from snora 0.69 to 0.72. Three things change for arama's users or
code:

- **Toasts keep their own time** (0.70, RFC-148). snora's toast stack now
  holds a toast while the reader is on it, and sends `on_dismiss` when its
  time is up. arama's own hold-and-sweep wiring (`Holds`,
  `snora::toast::subscription`, `on_toast_attention`) is deprecated. CI
  treats warnings as errors, so it has to be removed, and 0.73 removes
  `on_toast_attention` anyway.
- **Focus follows the control the reader chose** when rows arrive or leave
  around it (0.70, RFC-149), provided the control has an id that stays the
  same. arama's lists change while the reader is in them: the gallery grows
  during indexing, and the Cache list refreshes. This task makes sure focus
  stays where the reader put it.
- **The text-size setting also grows targets, icons and the focus ring**
  (0.71), through snora's own `Tokens::with_text_scale`. Today arama scales
  the type alone (§6.5, the owner's decision).

0.71's behaviour changes and 0.72's are checked against arama. Nothing in 0.72
is adopted (§5).

## 2. Background

- **Measured by the architect, 2026-12-15, from crates.io** (the shared dev
  worktree was busy with T101, so no local `cargo update` was run):
  - **Without the opt-in `system-appearance` feature, the same six crates
    move:** `snora`, `snora-core`, `snora-design`, `snora-interaction`,
    `snora-style` and `snora-widgets`.
  - The only new dependency is `mundy ^0.2`, optional and behind
    `system-appearance`, which this task does not turn on. `mundy` is
    already in the lockfile through iced.
  - `snora-interaction` 0.72 names `iced_core` and `iced_graphics` directly,
    both already in the lockfile through iced.
  - snora 0.72 declares `rust-version = "1.88"` and `iced ^0.14`, so neither
    the baseline (1.94) nor iced moves.
  - **§6.1 confirms all of this with the real lockfile diff.**
- **What moves, filtered to what arama uses:**

  | snora change | Where arama meets it |
  |---|---|
  | 0.70 §5: `design::button` variants and chips return `Button`/`Chip`/`Removable`, not `Element` | `snora::design::button::link` in `crates/ui/widgets/src/dialog/settings_dialog/tab/about/view.rs:15`, inside `row![]` (which takes `Into<Element>`, so it may compile as it is). arama uses no chip |
  | 0.70 §6–§7: the stack keeps each toast's time and sends `on_dismiss` when it is up; `Holds`, `Holds::sweep`, `Holds::attend`, `snora::toast::subscription`, `on_toast_attention` deprecated | `holds` (`app/src/core.rs:259`, `:657`); `Message::ToastSweep` and `Message::ToastAttention` (`app/src/core/message.rs:151`, `:156`); their arms (`app/src/core/update.rs:60-61`) and handlers (`app/src/core/update/ui.rs`); `snora::toast::subscription` (`app/src/core/subscription.rs:45`); `.on_toast_attention(..)` (`app/src/core/view.rs:258`) |
  | 0.70 §6: `on_dismiss` is also sent when the time is up | `Toast::new(.., Message::ToastDismiss(id))` (`app/src/core.rs:806-820`); `handle_toast_dismiss` only removes the toast (`app/src/core/update/ui.rs`), so nothing needs separating |
  | 0.70 §8: a test that expires toasts through `Holds::sweep` fails | `toast_attention_hold_survives_a_sweep_and_expires_once_released` (`app/src/core/tests.rs:1239`) |
  | 0.70 §1–§4: focus follows a control whose id stays the same; a debug build warns, once per control, about a focused control with no stable id when the controls before it changed | the gallery (`Gallery::CURRENT_ITEM_ID` follows the current file by key, `crates/ui/main/src/core/views/gallery.rs:24-38`), growing during indexing; the Cache page's list; the *Similar pairs* list |
  | 0.71 §1: a disabled radio group is legible | arama's three radio groups (Settings → General) are never disabled: confirm |
  | 0.71 §2: a focused slider at its end, or a radio group with nowhere to go, keeps its arrow keys | the similarity slider (`app/src/core/tests/similarity_slider_left_arrow.rs`); arama's collection routing on the arrows (`app/src/core/update/keyboard.rs`) |
  | 0.71 §3: sheets grow with the text; a tab bar that does not fit wraps | arama uses neither: confirm |
  | 0.71 §4: a key press with Ctrl carries no `text` | `keyboard.rs` reads `key` and `modifiers`: confirm it reads no `text` |
  | 0.71 §5: `Tokens::with_text_scale` (100–200 %, five steps) scales the six text roles, every target floor, icons, the toast's × and the focus ring's width | arama's `TextScale` (`env/src/config/settings.rs:50`: Default 1.0, Large 1.25, Larger 1.5) scales typography alone, in `arama_theme::tokens()` (`crates/theme/src/lib.rs`) (§6.5) |
  | 0.71 §6: `header_menu` set to an empty element covers the page | arama sets no `header_menu`: confirm |
  | 0.71 §8, 0.72 §4: `snora-interaction`: `Control::on_key` deprecated, `MarkGlyph` `#[non_exhaustive]`, `Keyed` removed | arama's tests call `snora_interaction` directly: confirm none of these is named |
  | 0.72 §1: `snora::list`; §2: `system-appearance`; §3: a bad number no longer panics | not adopted here (§5) |

- **snora's guides, one per step:**
  - <https://nabbisen.github.io/snora/guides/migration-0.69-to-0.70.html>
  - <https://nabbisen.github.io/snora/guides/migration-0.70-to-0.71.html>
  - <https://nabbisen.github.io/snora/guides/migration-0.71-to-0.72.html>
  - <https://nabbisen.github.io/snora/design/text-and-target-size.html>
    (for §6.5)
- **0.73, announced but not released:**
  - disabled checkboxes, toggles, radio groups, selects and sliders will be
    drawn legibly rather than faded (RFC-150), so screenshots change;
  - `on_toast_attention` will be removed.

  This task removes `on_toast_attention` either way.

## 3. Applicable RFC and requirements

- [RFC 054](../proposed/054-keyboard-reach.md) §3.3 (focus stays where the
  reader left it).
- [RFC 052](../done/052-text-size-and-reach.md) §2 (text size; restart to
  apply, §2.4).
- [RFC 055](../proposed/055-page-layout.md) §7 (snora upgrades move
  captures once, before the layout work).
- WCAG 2.2:
  - 1.4.4 (resize text);
  - 2.2.1 (timing adjustable: a toast waits while it is read);
  - 2.4.7 (focus visible);
  - 2.5.8 (target size).
- The handoffs README rules:
  - isolation;
  - binaries only through `cargo test`, `cargo run` or
    `scripts/gui-session.sh`;
  - probes only in a scratch worktree with its own `CARGO_TARGET_DIR`;
  - toolchains only through a project-local `RUSTUP_HOME`;
  - tests in `tests.rs` files.

## 4. Change scope

- `Cargo.toml` and `Cargo.lock` (§6.1).
- `app/src/core.rs`, `app/src/core/message.rs`, `app/src/core/update.rs`,
  `app/src/core/update/ui.rs`, `app/src/core/subscription.rs` and
  `app/src/core/view.rs`, for the toast wiring (§6.3).
- `crates/ui/widgets/src/dialog/settings_dialog/tab/about/view.rs`, only if
  §6.2 needs `.into()`.
- A control's id, made once from its row's key, where §6.4 finds a warning
  on a control arama builds.
- `crates/theme/src/lib.rs`, and `env/src/config/settings.rs` if `factor`
  becomes unused (§6.5, if authorized).
- Tests under the existing `tests.rs` and `tests/` files; `CHANGELOG.md`.

## 5. Explicit non-change scope

- **No `snora::list`, no `system-appearance`, no theme that follows the
  system.** Each is a candidate for its own RFC; the architect writes them.
- **No runtime text-size switching** (RFC 052 §2.4 stands: a new size
  applies at the next start).
- **No change to `targets.min`** (44 px is WCAG 2.5.5, AAA; a separate
  decision).
- **No new text-size steps.** arama keeps its three, mapped onto snora's.
- **No layout changes.** If a capture or the matrix shows a layout defect
  this task did not cause, record it for T095–T098.
- **No override of snora's toast timing, marks, ring or targets.**

## 6. Required implementation

1. **The upgrade.**
   - In `[workspace.dependencies]`, set both `snora` and `snora-interaction`
     to `"0.72"`, then
     `cargo update -p snora -p snora-interaction`.
   - **Report the lockfile diff.** Expected: the six crates of §2, each
     0.69.0 → 0.72.0, one copy of each, and nothing else. **If anything
     else moves, stop and report it.**
   - **If snora 0.73.0 is released before you start, do not retarget.**
     Tell the architect, who re-measures and amends this handoff.
2. **Build.** `cargo check --workspace --all-targets --locked`.
   - **The one expected compile change** is §2's `button::link`. Add `.into()`
     only if the compiler asks.
   - Fix every deprecation warning by removing what is deprecated (§6.3,
     §6.7), never with `#[allow(deprecated)]`.
3. **Toasts: delete arama's own time-keeping.**
   - **Remove:**
     - the `holds` field;
     - `Message::ToastSweep` and `Message::ToastAttention`, and their arms
       and handlers;
     - `snora::toast::subscription(..)`;
     - `.on_toast_attention(..)`;
     - every doc comment that explains them.
   - **Keep `Message::ToastDismiss` and `handle_toast_dismiss`.** Confirm,
     from snora 0.72's source, that the stack sends `on_dismiss` when a
     transient toast's time is up. Say which of arama's toasts are
     persistent, and why (0.69 §1: every error is persistent by default).
     Confirm from source.
   - **Replace `toast_attention_hold_survives_a_sweep_and_expires_once_released`**
     with tests on arama's own `update`:
     - `ToastDismiss(id)` removes exactly that toast;
     - an unknown id removes nothing.
     - snora's testing guide (`docs/src/guides/testing.md` in snora, 0.72)
       says how to test an expiry. If it shows a way to drive the stack's
       time headlessly, add a test that a transient toast's `on_dismiss`
       arrives after its time, and not while the toast holds focus.
     - If it shows no way, say so, and §6.3's real-window check is the
       evidence.
   - **In a real window** (`scripts/gui-session.sh`, keyboard only, the
     §6.6 triggers T101 used on the Cache page):
     - a success toast left alone disappears after its time;
     - the same toast, with Tab moved onto its ×, is still there after its
       time, and leaves once focus moves off;
     - an error toast stays.
     - Give the times you observed.
4. **Focus that follows the reader's control (RFC-149).** Run a **debug**
   build through `scripts/gui-session.sh`, with standard error kept. Do
   each of these with focus on the named control:
   - **Index a folder** with focus on a gallery item, while thumbnails
     arrive before and after it (the T087 two-folder fixture, plus files
     added during the run).
   - **Refresh the Cache list** with focus on a row.
   - **Type into the gallery filter** with focus on the field.
   - **Move through *Similar pairs*** if the models are present. If they
     are not, say so; that is carried.
   - **For every warning line snora prints:** name the control, and say
     whether arama builds it.
     - For each one arama builds, in a list whose rows change while it is
       focused, give it an id made once from the row's key: never its
       position, never `Id::unique()` in `view`.
     - snora's own controls (rail, crumbs, menu items, toast ×) are never
       warned about; if one is, report it.
   - **Headless test for the gallery:** with focus on the current item, add
     files whose keys sort before it, rebuild the frame with the carried
     cache, and assert two things:
     - focus is still on `CURRENT_ITEM_ID`;
     - the current key is unchanged.
   - **Real window:** the same, with one capture before and one after.
5. **The text-size setting through snora (the owner's decision).** In
   `arama_theme::tokens()`, replace `scale_typography(..)` with
   `tokens_for_preset(..).with_text_scale(step)`:
   - `TextScale::Default` → `Percent100`;
   - `Large` → `Percent125`;
   - `Larger` → `Percent150`.

   Then:
   - Delete `scale_typography`, and `TextScale::factor` if nothing else
     uses it (`App::settings()`'s `default_text_size` reads the tokens'
     body size, so iced's own text still follows, at the next start).
   - **What changes for the reader:** at Large and Larger, targets,
     icons, the toast's × and the focus ring's width grow with the text,
     and spacing does not (snora's page, "What follows the scale").
   - **Tests:**
     - Extend `crates/theme/src/tests/ring_contrast.rs`'s band assertion
       to every preset at every step (`ring_offset >= ring_width + 2`).
     - Add a test that each step's body size is what it was before (16,
       20, 24): the type must not change.
   - **The layout matrix at Large and Larger (§6.8):** every changed
     result, with its reason. Larger targets in a 760 × 520 window may
     fail a rule. **Report each failure with figures, and do not weaken a
     rule.** The architect decides whether it is this task's or T095's.
   - **Captures at Larger**, after:
     - the rail;
     - Settings → General;
     - a focused gallery thumbnail at the grid's edge (the inset from
       T101's R7 follows `ring_offset`, so it grows with the ring);
     - a toast.
   - **If the owner strikes §6.5:** leave the text-size code as it is, and
     say so in the package.
6. **0.71's behaviour changes, checked.**
   - `similarity_slider_left_arrow.rs` passes unchanged.
   - **Add a test:** the slider at its minimum, Left arrow, publishes no
     message and moves no collection. Do the same for the radio group at
     its first option.
   - **Confirm by `grep`, and quote the result:**
     - `keyboard.rs` reads no `text` from a key event;
     - arama sets no `header_menu`;
     - no sheet or snora tab bar;
     - no radio group is disabled.
7. **`snora-interaction` in arama's tests.** Confirm that no test names
   `Control::on_key`, `MarkGlyph` or `Keyed`. If one does, follow 0.71 §8.
   - 0.70 §4 may change where focus lands in a test that pinned it after
     rows arrived. **If a focus test's expectation changes, report the
     test, what it asserted, and why, before changing it.**
8. **The headless checks.** Run the layout matrix and the Tab-stop
   inventory on `main` and on your commit. **List every result that
   changed, and why.** No blanket re-baseline. With §6.5 authorized, the
   matrix's Large and Larger rows are expected to change; anything at
   Default needs its own reason.
9. **The book's corrections.** Go through the "Re-check" rows of the three
   guides, as T101 §6.10 did, each answered from arama's source:
   - 0.70's "Who is affected" table;
   - 0.71 §6;
   - 0.72's table.
10. **`CHANGELOG.md` `[Unreleased]`:**
    - snora 0.72;
    - a toast now waits while you are on it, as before, kept by snora;
    - focus stays on the item you chose while the gallery fills during
      indexing;
    - with §6.5, larger text sizes also make buttons, icons and the focus
      ring larger.

    Plain words, as the existing entries are.

## 7. Required tests

- §6.3's toast tests; §6.4's gallery focus test; §6.5's ring and body-size
  tests; §6.6's slider and radio tests.
- **Gates, run locally** (through `scripts/guarded-run.sh`, one at a time),
  with `ARAMA_DATA_HOME` and the four `XDG_*` homes in `.git-exclude/tmp/`:
  - `cargo fmt --all --check`;
  - `clippy --all-targets -D warnings` and the tests for the crates this
    task changes;
  - the untranslated strings check;
  - the test-layout check.

  **The rest is CI's:** `test --workspace`, `audit`, `deny`, the MSRV check,
  and the native smoke on macOS and Windows.
- `cargo +1.94 check --workspace --locked` only if a dependency other than
  the six moved, with `RUSTUP_HOME="$PWD/.git-exclude/tmp/rustup-1.94"`.
  Check `rustup toolchain list` under it first.
- **The local resource rules apply:** half the cores, `nice 19`,
  `ionice -c3`, one heavy run at a time. Report each heavy run's duration
  and peak temperature.

## 8. Required documentation updates

- `CHANGELOG.md` (§6.10).
- The doc comments of everything §6.3 removes, removed with it.
- `crates/theme/src/lib.rs`'s `tokens()` doc comment (§6.5).
- Nothing in `docs/src/users/`, unless the text-size page there says the
  setting changes text only. If it does, correct that one sentence.

## 9. Acceptance criteria

- **Dependencies:** exactly the six snora crates moved, each once in
  `Cargo.lock`; the baseline and iced are unchanged.
- **Deprecations:** no deprecated snora API is named anywhere, and no
  `#[allow(deprecated)]` is added.
- **Toasts:**
  - arama keeps no toast time of its own;
  - a transient toast leaves after its time, and stays while focus is on
    its ×;
  - an error toast stays.
  - All three are observed in a real window, with the times.
- **Focus:** focus stays on the reader's gallery item while thumbnails
  arrive before it, headless and in a real window. Every snora warning on
  arama's own controls is answered with an id from the row's key, or
  reported.
- **Text size (if authorized):** each step's type is unchanged; targets,
  icons and the ring grow; the ring keeps its band at every step. Every
  matrix change has its reason.
- **0.71's changes:** each is confirmed or tested (§6.6, §6.7).
- **Gates:** every gate green.

## 10. Prohibited shortcuts

- `#[allow(deprecated)]`, or keeping deprecated wiring "for now".
- Keeping `Holds` or `ToastSweep` behind `#[allow(dead_code)]`.
- An id made from a row's position, or made in `view` (`Id::unique()`).
- Changing a focus test's expectation without §6.7's report.
- Weakening a layout-matrix rule, or a blanket re-baseline.
- A bare `cargo update`, or turning on `system-appearance`.
- Running any arama binary except through `cargo test`, `cargo run` or
  `scripts/gui-session.sh`; never by name or glob from `target/`.
- Inferring §6.3–§6.5's behaviour from the guides instead of observing it.

## 11. Module boundaries

- `app/src/core` (toasts, tests).
- `crates/theme` (§6.5).
- `crates/ui/main` and `crates/ui/widgets`: only ids (§6.4) and the
  `.into()` (§6.2).
- `env` only for `TextScale::factor` (§6.5).
- No change to `crates/ui/layout`, the engine, or the cache.

## 12. Compatibility constraints

- Rust 1.94; iced 0.14 unchanged.
- Linux is observed here; macOS and Windows build and run their native smoke
  in CI (the architect watches them after pushing).
- Settings files from 0.44.0 load unchanged: `TextScale`'s stored values do
  not change.

## 13. Security constraints

None new. The usual isolation applies: nothing is written outside
`.git-exclude/tmp/`.

**The captures and logs show no user name, home path or e-mail address.**
- Use T101's triggers, whose toast text cannot contain a real path.
- Skip the setup screen before any capture.
- Redact cargo's absolute paths in kept logs.
- View every capture before it is kept.

## 14. Known risks

- **Larger targets at Larger text may not fit** the 760 × 520 minimum in
  places (§6.5). Report each case; do not weaken a rule.
- **The ring is 3 px wide at 150 %,** so its reach grows. T101's R7 inset
  reads `ring_offset`, so it follows; confirm it in the edge capture.
- **Debug-build warnings may be many** while indexing. List each control
  once, not each line.
- **snora 0.73 may be released during the task.** Finish on 0.72 (§6.1).
- **T101 lands first,** including its R7 grid inset. Start from `main`
  after 0.44.0 is tagged.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Did exactly the measured set move? | machine | the lockfile diff vs §2 |
| Is the deprecated wiring gone? | machine | the diff; `grep` for each removed name, empty |
| Do toasts expire, wait, and stay? | unit, real UI | §6.3's tests; three real-window observations, with times |
| Does focus stay on the reader's item while rows arrive? | headless, real UI | §6.4's test; before/after captures; the warning list |
| Does the text size grow targets but not change the type? | unit, headless, real UI | §6.5's tests; matrix rows; four captures at Larger |
| Are 0.71's changes harmless to arama? | unit, review | §6.6's tests and `grep`s |
| What else moved? | headless | §6.8 before/after, with reasons |
| Do the books' corrections apply? | review | §6.9, row by row |

### 15.2 Deliverables

The commit, and the rows above, observed.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point`
section: the commit, the `git show` command, and full repo-relative paths, one
per line, to the evidence files.
- Report observed output only; a check not run is recorded as not run.
- **Describe a capture only from what you have measured in it.**
- You cannot push: report the commit, and the architect pushes.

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
