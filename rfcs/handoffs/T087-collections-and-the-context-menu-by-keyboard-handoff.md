> **PROPOSED 2026-12-03. This handoff awaits the owner's authorization.** Do
> not start before the banner says AUTHORIZED.
>
> **When to start:** after T093 part 3 (review 198's follow-up) and T100's
> rework (review 201). One task at a time. The local machine resource rules
> apply (handoffs README).

# T087 Handoff — collections and the context menu by keyboard; focus that stays

## 1. Purpose

The last part of RFC 054 (keyboard reach), and 0.44.0's last feature task.
After it:

- a keyboard-only user can move through the gallery, the similar-pairs list,
  the media focus strip and the folder tree with the arrow keys, and open an
  item with Enter;
- they reach *Open with default app* and *Show in file manager*;
- focus stays where they left it after they activate a rail item or a
  Settings tab.

RFC 054 §6's keyboard-only walk then passes from start to finish.

## 2. Background

- **Phase 0 (T085, review 189) answered every question with yes:**
  - **Q1:** `focusable::find_focused()` returns a `snora::control`'s own id,
    at about 44 µs over 1,000 widgets.
  - **Q3:** wrapping the folder tree in one outer `snora::control` never turns
    a row's own click into a press of the wrapper. `Control::update` runs its
    content first and returns if the event was captured.
  - **Q6:** an `Operation` gives a widget's `bounds` from an id alone, with no
    pointer.

  So none of RFC 054 §3.5's fallbacks are needed.
- **Today:**
  - every gallery thumbnail is a `mouse_area`, not a control;
  - the folder tree's own key handling (`iced-swdir-tree` 0.9,
    `DirectoryTree::handle_key`) is never called;
  - the context menu opens only on a right click.
- **Found by T093's walk** (review 198, follow-up of 2026-12-03): after Enter
  on a rail item or a Settings tab button, **nothing holds focus**, and the
  next Tab starts again from the first stop. RFC 054 §3.3 says focus stays on
  the rail item that opened Settings. This is a defect against an accepted
  RFC.
- **RFC 055 (page layout, proposed)** wants the gallery's grid geometry to
  come from one function, shared by drawing and by the arrow keys (§3.2). This
  task lands first, so it writes that function.

## 3. Applicable RFC and requirements

- RFC 054 §3.3, §3.5, §3.6 and §6.
- RFC 055 §3.2: one source for the grid's geometry.
- RFC 048: library scale. Cost per key must not grow with the library.
- The owner's two principles:
  - "finally clean, safe and secure, and robust and sophisticated design";
  - "APIs and UI/UX for users not to be confused or misunderstand".

## 4. Change scope

- **The gallery:**
  - `crates/ui/main/src/core/views/gallery/view.rs`;
  - `crates/ui/main/src/core/views/gallery.rs`;
  - `crates/ui/main/src/core/components/gallery/image_cell.rs`;
  - a new geometry module beside them.
- **The similar-pairs list:** `crates/ui/widgets/src/dialog/similar_pairs_dialog/`.
- **The media focus dialog:** `crates/ui/widgets/src/dialog/media_focus_dialog/`,
  for the strip and the two file actions.
- **The aside:** `crates/ui/layout/src/aside.rs`, for the tree's focus target.
- **The arrow routing:**
  - `app/src/core/update/keyboard.rs`;
  - `app/src/core/update.rs`;
  - `app/src/core/message.rs`.
- **Focus continuity:** wherever the rail item and the Settings tab button are
  activated (`app/src/core/update/ui.rs` and `app/src/core/update/component.rs`
  are the likely places).
- **`Cargo.toml`:** `advanced` added to the existing `iced` features (§6.1).
- **The layout matrix:** `app/src/core/tests/layout_matrix.rs` gets a
  populated gallery.
- `CHANGELOG.md`, and the user docs on keyboard use.

## 5. Explicit non-change scope

- **No page-layout change** (RFC 055).
  - The gallery's geometry function keeps today's rule: cells at the slider's
    size, and the leftover at the end. T097 changes only the function's body.
- **No virtualisation** (RFC 048, phase 2).
- **No new global shortcuts** (RFC 054 §7).
- **No change to what an item does when opened**, only to how it is reached.
- **No change to `iced-swdir-tree`**, unless §6.5 finds the tree cannot be
  driven cleanly from arama. Then stop, and report it.

## 6. Required implementation

1. **Finding the focused control: iced's `advanced` feature.**
   - RFC 054 §3.5 left a choice between the `advanced` feature and a direct
     `iced_runtime` dependency. **Use the feature.** It adds re-exports of
     crates already in the lockfile, and no new crate.
   - Show with `cargo tree` that the lockfile's package set is unchanged, and
     that `cargo deny check` still passes.
2. **One current item per collection** (RFC 054 §3.5).
   - **Each collection keeps a current index.** A click sets it, and so does
     an arrow.
   - **Only the current item is a `snora::control`,** with a stable id per
     collection. Every other item stays a plain click target, so Tab costs one
     stop per collection, whatever the library's size.
   - **Arrow keys act only while that control holds focus.** The arrow
     arrives through `keyboard::listen()`, then a `find_focused` task, then a
     message, then the move.
     - An arrow while focus is anywhere else changes nothing.
     - Test this for the *Similar pairs* button, the folder field and the
       slider.
   - **The move.**
     - ← and → move by one; ↑ and ↓ by a row (§6.3); Home and End go to the
       ends.
     - The move is clamped at the ends, with no wrap. A user who holds an
       arrow stops at the edge and is not thrown to the other end.
     - Then return `operation::focus(id)` for the item that is now current,
       and scroll it into view.
   - **Enter opens the current item,** the same as a double click.
   - **When the collection changes** (a new folder, a filter, a rescan), the
     current item is kept if it still exists; otherwise it is the first item.
     An empty collection has no current item, and no Tab stop.
3. **The grid's geometry has one source** (RFC 055 §3.2).
   - **One function:**
     `grid_geometry(available_width, thumbnail_size, gap) -> GridGeometry { columns, cell_width }`.
   - **The view draws with it, and ↑ ↓ move by its `columns`.**
   - **The width it is given is the width the grid's own content gets:**
     inside the scrollable, so the scrollbar is already subtracted. The view
     and the update read that width from one place (for example, a `sensor`
     around exactly that element). They never use two measurements.
   - **A test:** for a range of widths and every slider step, the number of
     columns the view lays out equals the `columns` the arrows use.
4. **The other collections:**
   - **Similar pairs:** a list. ↑ ↓ move, Enter opens the pair. When the
     dialog opens, focus starts on the first pair, or on *Close* while
     scanning or empty (RFC 054 §3.3).
   - **The media focus strip:** a row. ← → move, Enter shows the item. When
     the dialog opens, focus starts on the current item, or on *Close* if the
     strip is empty.
5. **The folder tree** (RFC 054 §3.5, Phase 0 Q3).
   - Wrap the tree in **one** outer `snora::control`: one Tab stop for the
     tree.
   - While it holds focus, arama passes the keys the tree maps (arrows, Home,
     End, Enter, ← →) to `DirectoryTree::handle_key`.
   - A row's own click still selects the row. Prove that with a headless test
     that clicks a row and checks that the wrapper published nothing.
6. **The context menu by keyboard** (RFC 054 §3.6).
   - **Required:** the media focus dialog gets *Open with default app* and
     *Show in file manager* as controls, after the strategy choice and before
     *Close*.
   - **Also in this task** (Phase 0 Q6 answered yes): **Shift+F10 and the
     Menu key** open the context menu for the current gallery item, placed at
     the item's bounds from an `Operation`. snora handles the menu's own keys.
   - If this second part turns out to need more than an `Operation` and the
     existing menu, stop and report before going further.
7. **Focus stays where the user left it** (RFC 054 §3.3; the walk's
   finding).
   - After Enter or Space on a rail item, focus is on that rail item.
   - After Enter or Space on a Settings tab button, focus is on that tab
     button.
   - **First find out whose this is**, headlessly: activate the item, then
     run `find_focused`.
     - If arama's page change loses it (for example, the tree under the body
       changes shape), restore it with `operation::focus(id)` in the same
       update.
     - If snora's side bar loses it, report it. The architect writes to
       snora, and arama restores focus in the meantime.
   - **Toasts are not focus targets on their own.** A toast that appears
     after an action must not take focus from the control the user is on.
     Check this, and report it.

## 7. Required tests

Headless, in the test layout T092 established (`tests.rs` and `tests/`; no
inline modules; files named for what they check, not for a task number).

- **The arrow mapping, as a table:** index, columns, count and key in, new
  index out. Include the ends, a last row that is not full, one column, and
  an empty collection.
- **The geometry agreement** (§6.3).
- **Arrows are ignored off the collection:** with focus on the *Similar
  pairs* button, the folder field, the slider, and nothing at all.
- **Focus follows the current item:** after each arrow, `find_focused` is the
  collection's id, and the current index is the expected one.
- **The current item survives a change of collection**, or falls back to the
  first, or disappears when the collection is empty (§6.2).
- **The dialogs' starting focus:** *Similar pairs* (first pair, or *Close*)
  and Media focus (current item, or *Close*). Also the return of focus on
  close (RFC 054 §3.3).
- **The tree:**
  - one Tab stop;
  - the keys reach `handle_key`;
  - a row click does not press the wrapper.
- **The context menu:** Shift+F10 and Menu open it for the current item. Its
  position equals the item's bounds.
- **Focus continuity:** the rail item and the Settings tab button both keep
  focus after activation (§6.7). These tests fail on today's code; show that
  in the package.
- **The tab-stop inventory** (`app/src/core/tests/tab_stop_inventory.rs`).
  - Update its counts **only** for the collections' new stops, each with its
    reason.
  - A populated gallery adds exactly one stop.
- **The layout matrix** gets a populated gallery screen state (RFC 054 §5).
- **Cost:** `-p arama` and the changed crates' tests only, through
  `scripts/guarded-run.sh`. Report the duration and the peak temperature.

## 8. Required documentation updates

- **`CHANGELOG.md`**, under *Unreleased*:
  - the gallery, the similar-pairs list, the media focus strip and the folder
    tree by keyboard;
  - the two file actions in the media focus dialog;
  - Shift+F10 and Menu;
  - focus now stays on the rail item and the tab after use.
- **`docs/src/users/`:** the keyboard page, if there is one. Otherwise, one
  section on the keys for collections.

## 9. Acceptance criteria

- Every collection is one Tab stop, operable with the arrows and Enter.
- The cost per key does not depend on the library's size.
- The arrows never act on anything except the focused collection.
- The grid has one geometry function, used by both the view and the arrows,
  and a test proves they agree.
- Both file actions can be reached by keyboard.
- Focus stays on the rail item and the tab after activation.
- **RFC 054 §6's walk passes, steps 1 to 8,** in one fresh isolated session.
  Use the T093 helpers (`gui_session_key`, `gui_session_type`), not
  `xdotool`.
  - Dismiss or wait out every toast before counting Tabs (review 198's
    finding).
  - Capture only after the screen is still.

## 10. Prohibited shortcuts

- One control per thumbnail, or per pair, or per tree row.
- A second calculation of the grid's columns anywhere.
- Wrapping at the ends.
- Arrow handling that does not check focus first.
- Restoring focus with a fixed id that does not belong to the item the user
  activated.
- A direct `iced_runtime` dependency.

## 11. Module boundaries

- **The collections** own their current index, and they render the current
  item as the control.
- **`app`** routes keys and asks `find_focused`. It does not know any
  collection's layout beyond `grid_geometry`.
- **`iced-swdir-tree`** is used through its public API only.

## 12. Compatibility constraints

- No settings or cache format change.
- Pointer behaviour is unchanged: a click, a double click and a right click
  do what they do today.

## 13. Security constraints

- *Open with default app* and *Show in file manager* keep their existing
  implementation and checks. The keyboard path calls the same function as the
  menu, never a copy.

## 14. Known risks

- **`keyboard::listen()` sees an arrow only when no widget captured it**
  (RFC 054 §3.5). Inside a text field or a slider, the arrows stay theirs, and
  that is correct.
- **Scrolling the current item into view** needs the item's bounds, from an
  `Operation`, and the scrollable's id. Test it with a gallery taller than the
  window.
- **T100's rework touches `app/src/core/update/`** too. Rebase onto it, and
  do not resolve conflicts by dropping either side's tests.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Are the arrow mapping, the geometry agreement, the focus checks and the tree right? | headless | the tests in §7 |
| Was focus continuity broken before, and fixed now? | headless | the §6.7 tests, failing before and passing after |
| Is the lockfile's package set unchanged by `advanced`? | machine | `cargo tree` before and after; `cargo deny check` |
| Does the whole walk pass? | real window | RFC 054 §6, steps 1–8, one capture per step, after the screen is still |
| What did it cost? | machine | the guard's lines |

### 15.2 Deliverables

- A commit on a branch in `.git-exclude/tmp/dev-worktree`, rebased onto
  `origin/main`.
- The rows above.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point` section
holding:

- the branch and the commit;
- the `git show` command;
- full repo-relative paths, one per line.

You cannot push: the architect pushes.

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
