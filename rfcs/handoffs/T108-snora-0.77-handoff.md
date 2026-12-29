> **AUTHORIZED by the project owner, 2026-12-23** (*"Yes."*, in answer to
> the architect's proposal to move to snora 0.75 and remove the stale-focus
> workaround). Written by the architect from snora's letter
> (`.git-exclude/upstream/snora/receive/0.75.0/snora-0.75.0-to-arama-stale-focus-fixed.md`)
> and snora's migration guide 0.74 → 0.75.
>
> **Retargeted to snora 0.76, authorized by the owner, 2026-12-24** (*"Yes."*,
> in answer to the architect's proposal to go from 0.74 to 0.76 in one step,
> with two added checks: §6.6 and §6.7). From snora's letter
> (`.git-exclude/upstream/snora/receive/0.76.0/snora-0.76.0-to-app-teams-controls-that-did-not-fit.md`)
> and the migration guide 0.75 → 0.76.
>
> **Retargeted to snora 0.77, authorized by the owner, 2026-12-27** (*"Yes.
> Authorized."*), with §6.8 added. From snora's letter
> (`.git-exclude/upstream/snora/receive/0.77.0/snora-0.77.0-to-app-teams-tab-works-by-itself.md`)
> and the migration guide 0.76 → 0.77. The owner also authorized the
> architect to retarget a snora task that has not started to the newest
> release; **once you start, finish on 0.77** and report a newer release
> without moving to it.
>
> **When to start:** after T102 is accepted and on `main`; before T106.
> Start from current `main`. One task at a time.
>
> **Paused 2026-12-29 at `6eda3b5` (`t108-work`), waiting for T110**
> (owner: *"Yes."*). Review 208, round 2, found that five tests fail on
> 0.76+ through an iced software-renderer bug that arama reaches whenever
> an image cannot be decoded. T110 removes that path. Once T110 is on
> `main`, rebase `t108-work` onto it, confirm the five tests pass
> unchanged, then finish review 208's R2 to R4.

# T108 Handoff — snora 0.77: snora's stale-focus fix replaces arama's workaround, controls that do not fit are no longer lost, and Tab works by itself

## 1. Purpose

In T105 we found that a snora control disabled while it had focus kept
that focus, and showed its ring again when it was enabled, beside the
control that had focus by then. We reported it to snora. Until snora
fixed it, arama worked around it with `unfocus_stale`, which takes focus
off the control in the update that enables it again.

snora 0.75.0 fixes it (RFC-157): **a control that is disabled lets go of
focus. Nothing is focused, the next Tab carries on from that control,
and enabling it again does not give focus back.**

This task:

1. moves arama to snora 0.77, through 0.75 and 0.76;
2. removes `unfocus_stale` and its call sites, because snora now does
   what it did;
3. shows, with the T105 tests left unchanged, that snora's fix covers
   every case the workaround covered;
4. finds every arama control that 0.76 reports as having no room
   (§6.6);
5. checks that Home, End, Page Up and Page Down still do one clear
   thing in arama's two dialogs that hold a list (§6.7);
6. deletes arama's own Tab wiring, which snora 0.77 makes unnecessary,
   and moves the tests off the deprecated `traverse` (§6.8).

snora 0.76.0 fixes a fault: a control that did not fit was not drawn,
yet Tab stopped on it and Enter pressed it. From 0.76, a dialog, a side
bar and an inline menu scroll; a header, a breadcrumb and a notice
continue on a further line; and **a control less than 1 px wide or high
is not a Tab stop and cannot be pressed.** A row of arama's own that
holds more than fits still squeezes its last controls: snora cannot wrap
it, and a debug build names each control squeezed to nothing.

## 2. Background

- **snora 0.77.0** was published on crates.io on 2026-12-26: the same six
  crates, rust-version 1.88, licence Apache-2.0.
- **The migration guide 0.76 → 0.77**
  (https://nabbisen.github.io/snora/guides/migration-0.76-to-0.77.html):
  - **§1 Tab.**
    - `render`, `design::render` and `responsive_render` answer Tab and
      Shift+Tab themselves (RFC-161). The stops and their order are
      those of `traverse`.
    - `snora::keyboard::traverse` is deprecated, and removed in 0.80.
    - If `render` is the whole window, delete what you wired.
    - Called from `iced::keyboard::listen()`, it works as before and is
      not needed. Called from `iced::event::listen_with`, one press
      would move focus twice.
    - A layer of the app's own stacked over `render` needs the whole
      view wrapped in `answer_tab`; nothing warns if it is not.
    - A listener no longer hears Tab.
    - F6 and shortcuts are unchanged.
  - **§2 Toasts.**
    - A toast is wider at larger text, in proportion. At 100 % it is the
      same, to the pixel.
    - A message that does not fit scrolls, instead of being cut.
    - Toasts stand aside from the control the keyboard is on, and come
      back when focus leaves. Three cases remain where a control can be
      under a toast.
- **arama and 0.77, measured by the architect on `main` at `cd9ac76`
  (T102):**
  - `render` is the whole window: `app/src/core/view.rs` returns
    `render(…)` in both of its branches, with no layer over it. **No
    `answer_tab` is needed.**
  - Tab arrives through `iced::keyboard::listen()`
    (`app/src/core/subscription.rs`), not `listen_with`, so nothing
    moves focus twice before the wiring is deleted.
  - The wiring to delete: `KeyRoute::Traverse` and its arm, which calls
    `snora::keyboard::traverse`, in `app/src/core/update/keyboard.rs`
    (`route_key`, `is_plain_tab`, and the dispatch), with the
    `message.rs` text that names it. F6's route (`cycle_zones`, zones)
    stays.
  - **28 files name `traverse`**, most of them focus tests that use it
    to simulate a Tab press:
    - 20 in `app`;
    - 4 in `crates/ui/main`;
    - 4 in `crates/ui/widgets`.

    Not every one calls the deprecated function. The compiler's
    deprecation warnings say which do.

- **snora 0.75.0** was published on crates.io on 2026-12-23. It has the
  same six crates as 0.74 (snora, snora-core, snora-design,
  snora-interaction, snora-style, snora-widgets). rust-version is 1.88,
  and iced is ^0.14. The dependencies are the same as 0.74's.
- **The migration guide 0.74 → 0.75**
  (https://nabbisen.github.io/snora/guides/migration-0.74-to-0.75.html):
  - **§1 The focus ring is drawn from `palette.focus`.**
    `FocusTokens::ring_color` is no longer drawn, and it and
    `FocusTokens::new` are deprecated (removed in 0.78).
    `Palette::check` now holds the focus colour at 4.5:1. The presets are
    unchanged.
  - **§2 A press shows on every control:** a 2 px ring inside the edge,
    in the label's colour, while the control is pressed, by pointer or
    by key. Nothing changes at rest. A text input, a radio group and a
    slider draw none.
  - **§3 A disabled control lets go of focus** (§1 of this handoff). If
    a press disables its own control and you relied on focus moving on,
    move focus yourself from that update.
  - **§4** `keeps_place` in snora-interaction is deprecated.
  - **Fixed:** long bars no longer slow down with the square of their
    item count.
- **snora 0.76.0** was published on crates.io on 2026-12-24: the same six
  crates, rust-version 1.88, iced ^0.14, licence Apache-2.0.
- **The migration guide 0.75 → 0.76**
  (https://nabbisen.github.io/snora/guides/migration-0.75-to-0.76.html):
  - **§1 What does not fit is shown.**
    - A dialog, a side bar and a menu drawn by `render_menu` scroll, and
      Tab brings the focused control into view.
    - **Page Up, Page Down, Home and End scroll a dialog.** They scroll a
      side bar or an inline menu only while focus is inside it.
    - A header and a breadcrumb continue on a further line.
    - A name breaks between words, and inside a word only when the word
      is wider than its line. The content of a `snora::control` is the
      app's own and is not changed.
    - A toast taller than the window is still cut. A tab bar wraps; it
      does not scroll.
  - **§2 A control with no visible size cannot be pressed.**
    - A control or `snora::text_input` laid out less than 1 px wide or
      high is not a Tab stop, and lets go of focus.
    - A debug build says so once per control, by its id or its words.
    - A control only scrolled out of view is still a Tab stop.
  - **§3** A dialog's text in a `scrollable` of limited height, with its
    buttons outside, is no longer needed, but still good for long text.
    T104's *Similarity pairs* layout is exactly this; it stays.
  - **§4** `ToastReport`, `ToastStack::report` and
    `Control::on_focus_change` are removed from snora-interaction.
- **arama's exposure, measured by the architect on `main` at `387e31a`
  (pre-T102), and to be re-checked after T102:**
  - arama sets no `ring_color`, calls no `FocusTokens::new`, uses no
    `FocusTokens` struct literal, and calls no `keeps_place`. On T102's
    branch (`054cb74`), it uses none of 0.76's removed items either. arama's
    tokens are snora's `Tokens::light()` and `Tokens::dark()`
    (`crates/theme/src/lib.rs`, `tokens()`).
  - **One test reads the deprecated field:**
    `crates/theme/src/tests/ring_contrast.rs`,
    `focus_ring_meets_wcag_1_4_11_against_every_surface_a_control_sits_on`,
    takes `t.focus.ring_color`. From 0.75 that is no longer the colour
    drawn, so the test would measure a colour nobody sees.
  - **The workaround** is in `crates/ui/main/src/core/focus.rs`
    (`unfocus_stale`, `focus_if_unclaimed`, and the module's comment).
    `unfocus_stale` is called in four places:
    - `crates/ui/main/src/core/views/cache_page/update.rs`, twice
      (Refresh, on its two completion paths);
    - `app/src/core/update/cache.rs` (Prune, on completion);
    - `app/src/core/update/ffmpeg.rs` (Select ffmpeg folder, chained
      before `focus_if_unclaimed`).
  - **The tests that prove the workaround,** written in T105 to fail
    without it:
    - `crates/ui/main/src/core/views/cache_page/refresh_completion_leaves_only_the_filter_field_focused.rs`
    - `app/src/core/update/cache/prune_completion_leaves_only_the_target_field_focused.rs`
    - `app/src/core/update/ffmpeg/select_ffmpeg_folder_focus.rs`

    They run the focus task without redraws between the view that
    disables a control and the view that enables it again
    (`run_focus_task_no_redraw` in `crates/ui/main/src/test_support.rs`
    and `app/src/core/test_support.rs`). snora's letter says the control
    lets go "as soon as it is rebuilt with no handler, so it needs
    neither an operation nor an event", which covers that case too.

  - **In the two dialogs, arama's own keys are arrows only.**
    `app/src/core/update/keyboard.rs` lets Home and End through its gate
    (`is_collection_navigation_key`). But `similar_pairs_move_for_key`
    maps only Up and Down, and `media_strip_move_for_key` only Left and
    Right; only the gallery, a page, maps Home and End. From 0.76, Home,
    End, Page Up and Page Down scroll a dialog: in these two dialogs,
    those four keys are snora's alone. *(Corrected 2026-12-29: this item
    first said arama mapped Home and End in both dialogs. Review 208 found
    the error.)*

## 3. Applicable RFC and requirements

- RFC 053 (keyboard focus): one focus ring at a time; focus goes where
  the user expects after an action.
- T105's handoff and review 206: the stale-focus cases and their tests.
- RFC 052 §2.2: the focus ring and its contrast.
- snora RFC-153 (the focus colour) and RFC-157 (a disabled control lets
  go of focus), as the 0.74 → 0.75 guide describes them; RFC-158 and
  RFC-159 (what does not fit is shown; a control with no size is not
  pressed), as the 0.75 → 0.76 guide describes them.
- RFC 054 §3.5 (the collections' keys).

## 4. Change scope

- `Cargo.toml` (workspace): `snora` and `snora-interaction` 0.74 → 0.77,
  in lockstep, as the comment there requires; `Cargo.lock`.
- `crates/ui/main/src/core/focus.rs`: delete `unfocus_stale`. Keep
  `focus_if_unclaimed` (§6.3). Rewrite the module's comment so it
  explains what is left and why.
- The four `unfocus_stale` call sites (§2).
- `crates/theme/src/tests/ring_contrast.rs`: measure `palette.focus`
  (§6.4).
- Fixes found by §6.6 or §6.7 only where those sections allow it.
- `app/src/core/update/keyboard.rs` and `app/src/core/message.rs`: the
  Tab route goes (§6.8).
- The tests that call the deprecated `traverse` (§6.8).
- `CHANGELOG.md`.

## 5. Explicit non-change scope

- **The T105 tests** (§2's three files): no change to what they set up,
  run or assert. The only allowed edit is a comment that no longer holds,
  such as one that says a test fails without `unfocus_stale`.
- **`focus_if_unclaimed` and the *Select ffmpeg folder* focus it
  restores:** snora does not give focus back, so arama still must.
- **Behaviour after a press disables its own control:** this task adds
  no focus moves (§6.5 only lists them).
- No other snora API adoption, no restyling, no new `.id(...)`. No
  layout change beyond §6.6's.

## 6. Required implementation

### 6.1 The upgrade

Move `snora` and `snora-interaction` to 0.77 together, in one step;
read the three migration guides (0.74 → 0.75, 0.75 → 0.76, 0.76 → 0.77). Build and fix any
deprecation warning arama's own code raises; clippy runs with
`-D warnings`. Do not silence a deprecation with `#[allow]`. If one has
no replacement in the guide, stop and report it.

### 6.2 Remove `unfocus_stale`

Delete the function and its four call sites. Where a call site chained
it in front of something else, keep the something else, in the same
order. Each call site's comment that explains the workaround goes, and is
replaced by one line: from 0.75, snora drops a disabled control's focus
(RFC-157).

### 6.3 Keep `focus_if_unclaimed`

*Select ffmpeg folder* is disabled while its picker is open, and focus
goes back to it after the picker closes, unless something else has taken
focus meanwhile. 0.75 does not give focus back on enabling, by design,
so this stays. Check that it still works on its own: without
`unfocus_stale` before it, the button has no stale focus to clear.

### 6.4 The ring-contrast test

Take the ring colour from `t.palette.focus`. Keep the 3:1 floor against
every surface: WCAG 1.4.11 asks 3:1, and snora's own 4.5:1 is its
guarantee, not arama's requirement. Print the measured values before and
after the change, for both presets. If any value changes, report it.

### 6.5 Controls that disable themselves when pressed

List every arama control whose press disables it, at least while the
work it starts runs. Examples are Prune, Refresh, Cache this dir,
*Select ffmpeg folder*, Download, Load, Get, Recheck and Delete cache;
find them from `on_press_maybe` and the busy states, not from this list.
For each, give:

- where focus was after a keyboard press on `main` (0.74);
- where it is now (0.77);
- what arama does when the control is enabled again.

Change nothing for this. A case where focus vanishes and the user cannot
tell where they are is a finding for the architect, with the case named.

### 6.6 Controls that get no room

Run a **debug build** (snora names each control with no visible size
there) on every page and in every dialog and menu:
- at 760 × 520, with Larger text, in English and Japanese, in Light;
- with the states that make rows longest: a model loaded and missing;
  ffmpeg found and missing; a Cache page with rows; a long folder path in
  the header.

Report every message snora prints, with the page and state. For each:
- **A row of arama's own whose last control has no room:** make it
  wrap (`.wrap()`), as T102 did for the Settings tabs, and add a
  layout-matrix or Tab-stop-inventory test that fails without the wrap.
  Only a row; a change to a whole page waits for T095 to T098.
- **Anything else** (a page box wider than the window, such as the
  Settings box carried to T096): report it; do not fix it here.

A run with no message is reported too, with what was covered.

### 6.7 Home, End, Page Up and Page Down in the two dialogs

In the *Similarity pairs* dialog and the media focus dialog, with
enough items to scroll, press each of the four keys:
- with focus in the list or strip;
- with focus on another control of the dialog, such as *Close*.

For each case, give what moves: the current item, the list's own
scroll, the dialog's scroll. **The rule:** one press does what the
focused control means by it, and the current item stays in view. A
press that moves the current item and also scrolls the dialog away
from it breaks the rule.

If a case breaks the rule, **stop and report it with the case named**:
the fix (arama taking the key, or asking snora) is the architect's to
choose. Add a headless test only for what holds.

### 6.8 Tab: snora answers it, arama stops wiring it

1. **Delete arama's Tab route:**
   - `KeyRoute::Traverse`, `is_plain_tab` and the arm that calls
     `snora::keyboard::traverse`;
   - the comments and message text that describe them.

   F6 (`cycle_zones`) and the collection keys stay exactly as they
   are. Add no `answer_tab`: `render` is the whole window (§2). If a
   debug build says otherwise (controls beside `render`, or padding
   around it), stop and report it.
2. **The tests.**
   - A test that only used `traverse` to reach a control now uses
     whatever snora 0.77 gives tests for the same purpose. Find it in
     snora's 0.77 documentation and its own tests (`snora-interaction`
     is arama's dev-dependency for this).
   - If snora offers nothing that runs the same stops in a headless
     test, **stop and report it**, with the tests affected. The
     architect writes to snora. Do not keep `#[allow(deprecated)]`, and
     do not delete a test.
   - `route_key`'s tests in `app/src/core/update/keyboard/tests.rs`
     change with the route. Show what each asserted before and after.
   - **The Tab-stop inventory** (`app/src/core/tests/tab_stop_inventory.rs`)
     must give the same stops, in the same order, as on `main`. A
     changed row is a finding.
3. **Real Tab presses, in a release build, one window:**
   - Tab through the Explorer, the Cache page and Settings, and
     Shift+Tab back. Compare with the inventory.
   - F6 cycles the zones as before.
   - A toast's dismiss control is still reached by Tab after the
     footer's last stop. T102 round 2 (R3) recorded this order;
     compare against it.
   - With focus on a control under where a toast appears, the toast
     stands aside, and comes back when focus leaves. Capture both, at
     100 % and Larger.

### 6.9 CHANGELOG

Under Unreleased:
- snora 0.77;
- a dialog that is taller than the window scrolls;
- a control with no room is no longer reachable by Tab;
- a long toast message scrolls instead of being cut, and a toast stands
  aside from the control the keyboard is on;
- a pressed control shows a ring, also when pressed by key;
- a disabled control no longer keeps focus;
- arama's own workaround is removed.

## 7. Required tests

- **The three T105 test files pass unchanged** on 0.77 without
  `unfocus_stale`.
- **A check done once and not committed:** on 0.74, with
  `unfocus_stale` removed, the same tests fail.
  - Run it in a scratch worktree with its own `CARGO_TARGET_DIR`, removed
    afterwards.
  - Report each test's result.
  - This is what shows the tests still detect the defect, so that their
    passing on 0.77 means snora fixed it.
- `ring_contrast.rs` passes, reading `palette.focus`.
- §6.6: each wrap fix has a test that fails without it.
- §6.7: a headless test for each key and dialog that holds the rule.
- §6.8: the inventory unchanged; `route_key`'s tests; no deprecated call
  left; nothing ignored.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
  **on the final commit**, with the toolchain CI uses (stable). T102
  passed clippy locally at an early commit; files added later failed it
  in CI.
- `cargo test --locked --no-fail-fast` on the changed crates: no
  failures, nothing ignored for this task.
- Full workspace: CI.

## 8. Required documentation updates

- `CHANGELOG.md` (§6.9).
- `crates/ui/main/src/core/focus.rs`'s module comment (§4).
- The comment on the `snora`/`snora-interaction` lines in `Cargo.toml` if
  it names a version.

## 9. Acceptance criteria

- arama builds on snora 0.77 with no deprecation warning from its own
  code.
- `unfocus_stale` exists nowhere (`grep -rn unfocus_stale` finds only
  CHANGELOG or history notes).
- The T105 tests pass unchanged, and §7's 0.74 check shows they fail
  without the workaround there.
- `focus_if_unclaimed` still restores *Select ffmpeg folder*'s focus.
- §6.5's table is complete.
- §6.6's run is reported for every page, dialog and menu. No row of
  arama's own leaves a control with no room.
- §6.7's table is complete, and every case either holds the rule or is
  reported.
- arama no longer wires Tab. One press moves focus once, through the
  same stops as on `main`, forward and back.

## 10. Prohibited shortcuts

- Editing a T105 test's setup, steps or assertions to make it pass.
- Keeping `unfocus_stale` "for safety". snora's letter says leaving it in
  does no harm, but two mechanisms for one rule is exactly what this task
  removes.
- `#[allow(deprecated)]`.
- `#[ignore]` on any test.
- Moving focus anywhere new (§5).

## 11. Module boundaries

- `crates/ui/main` (focus.rs, cache_page/update.rs), `app` (update/cache.rs,
  update/ffmpeg.rs, update/keyboard.rs, message.rs), `crates/theme` (one
  test). The workspace manifests.
- Tests in `app`, `crates/ui/main` and `crates/ui/widgets` that call a
  deprecated function (§6.8), and §6.6's wrap fixes.
- No other change to `crates/ui/layout` or `crates/ui/widgets`.

## 12. Compatibility constraints

- MSRV stays 1.88.
- Settings files and the cache are untouched.
- Nothing at rest looks different (the guide's own table); only a
  pressed control draws its ring.

## 13. Security constraints

- No new dependency beyond snora's own 0.77 crates. `cargo deny check`
  passes: snora's licence is unchanged; report its licence field.
- Evidence contains no user name, home path or e-mail address.

## 14. Known risks

- **A test passes on 0.77 for another reason.** §7's 0.74 check is the
  guard: a test that also passes on 0.74 without the workaround proved
  nothing, and is reported as such.
- **Focus that vanishes after a self-disabling press** may read as lost
  focus to a keyboard user (§6.5). That is reported, not fixed here.
- **The press ring** changes how a pressed control looks. arama has no
  pixel-baseline tests that we know of; if one exists, report it, and
  regenerate it only with the architect's agreement.

- **The Tab-stop inventory may change** where a control had no size in a
  test state: it stopped being a Tab stop. Each changed row is reported
  with the control and its state. It is a finding (§6.6), not a new
  baseline.
- **0.76 and 0.77 are new** (released 2026-12-24 and 2026-12-26). A fault in it is reported to
  the architect, who writes to snora; it is not worked around here.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Does snora's fix cover every case the workaround covered? | unit | the three T105 files on 0.77, unchanged; and the same files failing on 0.74 without the workaround |
| Is *Select ffmpeg folder*'s focus still restored? | unit, real UI | its test; one real-window run: open the picker, close it, see where focus is |
| Is the ring colour measured where it is drawn? | unit | `ring_contrast.rs` output before and after |
| Where does focus go after each self-disabling press? | real UI | §6.5's table, one capture per row where focus vanishes |
| Does a press show, including by key? | real UI | one capture of a button held by Space, at 100 % and Larger |
| Does Tab move focus once, through the same stops, with arama's wiring gone? | unit, real UI | the inventory unchanged; a real Tab walk forward and back, compared with it |
| Do toasts stand aside, and is the toast still reachable? | real UI | captures at 100 % and Larger; the walk past the footer |
| Which controls get no room? | real UI | §6.6's debug-build log, per page and state; a capture for each |
| Do Home, End, Page Up and Page Down do one clear thing in a dialog? | unit, real UI | §6.7's table; its tests; a capture before and after for each case that breaks the rule |

### 15.2 Deliverables

The commit, §6.5's table and the rows above, observed.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point`
section: the commit, the `git show` command, and full repo-relative
paths, one per line, to the evidence files.
- Report observed output only; a check not run is recorded as not run.
- **Describe a capture only from what you have measured in it.**
- You cannot push: report the commit.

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
| Module boundaries | §11 |
| Compatibility constraints | §12 |
| Security constraints | §13 |
| Known risks | §14 |
| Required evidence | §15 |
| Review-request format | §16 |
| Authorization banner | Top of file |
