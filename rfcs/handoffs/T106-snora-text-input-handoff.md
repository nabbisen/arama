> **AUTHORIZED by the project owner, 2026-12-22** (*"Authorized. Revise
> it."*, in answer to the architect's proposal to revise T102 for snora 0.74
> and to write this task). Written by the architect after snora 0.74.0 was
> released (its letter:
> `.git-exclude/upstream/snora/receive/0.74.0/snora-0.74.0-to-app-teams-release-news.md`).
>
> **When to start:** after T102 is accepted and on `main` (this task needs
> snora 0.74 and T102's `arama_theme::direction()`). **Added 2026-12-23:**
> after T108 too, so the fields move on snora 0.77 (owner: *"Yes."*, 2026-12-23,
> 2026-12-24 and 2026-12-27). Start from current
> `main`. One task at a time. **T107 (packaging checks in CI) follows this
> one, then T095.**
>
> **Retargeted to snora 0.78, 2026-12-31**, under the owner's standing
> authorization (2026-12-27) to move a snora task that has not started to
> the newest release. From snora's letter
> (`.git-exclude/upstream/snora/receive/0.78.0/snora-0.78.0-to-app-teams-one-match-arm-and-zbus.md`)
> and the migration guide 0.77 → 0.78. The move is §6.0. The `zbus`
> security update the letter asks for is already on `main` (`00f0f38`).
> **Once you start, finish on 0.78**, and report a newer release without
> moving to it.

# T106 Handoff — snora's text input: fields whose edge, hint and focus you can see

## 1. Purpose

Move arama's five text fields from iced's `text_input` to snora's
`snora::design::text_input` (new in 0.74, RFC-151).

iced's field, as arama draws it today, has an edge of **1.6:1** against the
page (`#b4c7da` on `#f4f6f8`, measured by the architect from T105's
captures). WCAG 1.4.11 asks 3:1 for the boundary of a control, so a reader
with low vision may not see where a field is. snora measured iced's hint at
1.00–1.10:1. snora's field draws, with no styling of arama's:

- an edge of at least 3:1 in every state;
- **focus as the same colour and width as every other control's ring**, as
  the field's edge;
- the hint in italic at the muted level, so it is told from typed text by
  shape, not colour alone (upright in Japanese, which has no italic);
- a legible disabled value with the slash (arama has no disabled field
  today).

arama styles none of its fields today, so iced's look is what readers get.
After this task, every field in arama draws the same way as snora's other
controls.

## 2. Background

- **Measured by the architect, 2026-12-22, from the published 0.74.0
  source** (`.git-exclude/tmp/snora-074-src/x/snora-widgets-0.74.0/src/form/text_input.rs`):
  - **It is iced's own `text_input` inside**: iced's caret, selection,
    clipboard, word movement and input method are kept.
  - **API:** `snora::design::text_input(&tokens, value, direction)`, then
    `.hint(..)`, `.on_input(..)`, `.on_input_maybe(..)`, `.on_submit(..)`,
    `.id(..)`, `.width(..)`, `.secure(..)`. That covers every method
    arama's fields use today.
  - **`.id(..)` keeps iced's `focus(id)` working** (its doc: "so that
    iced's `focus(id)` reaches it"). T105's fixes focus two of these
    fields by id.
  - **Room for the slash at the start edge, in every state:** 1.25 em plus
    2 px (about 22 px at 100 %, 42 px at 200 %). The value, hint and caret
    start after it.
  - **A field with no `on_input` is inert:** no Tab stop, no focus, no
    selection or copy. A field disabled while focused loses its focus at
    the next rebuild. Every arama field always has `on_input`.
  - **"The hint is not a label"**: a hint is an example of what to type;
    what a reader must know goes in a label beside the field.
- **arama's five fields** (on `main` at `4a508a6`; T102 does not touch
  them):

  | Field | Where | Today's hint (en) | Methods used |
  |---|---|---|---|
  | The header's folder path | `crates/ui/layout/src/header/dir_nav/view.rs:10` | none | `on_input`, `on_submit` |
  | Cache: the directory to cache | `crates/ui/main/src/core/views/cache_page/view.rs:71` | `/path/to/directory…` | `on_input`, `on_submit` |
  | Cache: *Prune*'s target | `crates/ui/main/src/core/views/cache_page/view.rs:99` | `Target` | `id`, `on_input`, `width(Fixed(120.0))` |
  | Cache: *Filter by path* | `crates/ui/main/src/core/views/cache_page/view.rs:163` | `Filter by path…` | `id`, `on_input` |
  | Explorer: the filename filter | `crates/ui/main/src/core/views/gallery/view.rs:38` | `Filter by filename…` | `id`, `on_input` |

- **Three of the five use the hint as the field's only name** (*Target*,
  *Filter by path*, *Filter by filename*), and the header's field has
  neither. Labels change the page layout, so they are T097's (Explorer and
  the header) and T098's (Cache), not this task's (§5, §6.6).
- **arama's arrow routing** (`app/src/core/update/keyboard.rs`,
  `find_focused_collection`) routes the arrows to a collection only when
  that collection's control is focused. snora's field also keeps every
  arrow while it is focused. §6.4 tests that the two agree.

## 3. Applicable RFC and requirements

- [RFC 052](../done/052-text-size-and-reach.md) §2 (text size).
- [RFC 054](../done/054-keyboard-reach.md) §3.3 (focus stays where the
  reader left it) and §5.
- [RFC 055](../proposed/055-page-layout.md) §7 (snora upgrades move
  captures once, before the layout work).
- WCAG 2.2:
  - 1.4.1 (the hint is told from a value by shape);
  - 1.4.3 (contrast of the value and the hint);
  - 1.4.11 (non-text contrast: the field's edge, 3:1);
  - 2.4.7 (focus visible).
- The handoffs README rules:
  - isolation;
  - binaries only through `cargo test`, `cargo run` or
    `scripts/gui-session.sh`;
  - probes only in a scratch worktree with its own `CARGO_TARGET_DIR`;
  - tests in `tests.rs` files.

## 4. Change scope

- The three view files of §2's table.
- §6.0: the workspace manifest's `snora` and `snora-interaction` lines,
  `Cargo.lock`, and the tests 0.78's Tab wrap changes.
- Tests under the existing `tests.rs` and `tests/` files.
- `CHANGELOG.md`.

## 5. Explicit non-change scope

- **No labels added, and no hint reworded.** Which fields need a label is
  recorded (§6.6) for T097 and T098.
- **No styling of the field.** snora's look is the point; arama passes no
  `style`.
- **No dependency change beyond §6.0's move to snora 0.78.** `snora::design::text_input` is in the
  `design` and `widgets` features arama already enables.
- **No other control changes.** The ✕ and *Prune* beside these fields are
  T102's.
- **No change to what a field does:** the same messages on input and on
  Enter, the same ids, the same width.

## 6. Required implementation

0. **First, move snora from 0.77 to 0.78** (both `snora` and
   `snora-interaction`, in lockstep), as its own commit, before any field
   moves. What 0.78 changes for arama, read by the architect from the
   guide and arama's source:
   - **`MenuAction`:** arama matches on it nowhere, so no arm is needed.
     **Keep `on_close_menus`:** the guide says `render_menu` (arama's
     context menu) does not close itself.
   - **Removed APIs:** `FocusTokens::ring_color`, `FocusTokens::new` and
     `snora_interaction::keeps_place`. arama uses none of them after T108.
     The build proves it.
   - **Tab now wraps.** After the last control comes the first, and
     Shift+Tab on the first goes to the last; inside a dialog, focus stays
     in it. Every test that counts presses past an end, or expects nothing
     focused after the last control, changes. **List each changed test
     and its old and new expectation.** Don't change a test whose
     expectation 0.78 does not touch.
   - **An open select keeps focus on its own trigger** and is one extra
     Tab stop while open. Only the media viewer's *Cache lookup strategy*
     select is affected (`.on_open_change`). Re-run the Tab-stop inventory
     with it open and closed, and report both.
   - **Escape on an open select inside a dialog.** The guide says Escape
     closes the list through `on_open_change(false)`, but not whether the
     key then also reaches arama, whose Escape closes the dialog.
     **Required:** a headless test in which Escape with the select open
     closes the list only, and a second Escape closes the dialog. If the
     first Escape closes both, stop and report it; the architect decides
     with snora.
   - **No visible change at rest.** The rows of an open select are as wide
     as the list, and a menu row is highlighted under the pointer. Report
     any layout-matrix or capture row that changes, with why.
1. **Move each field.** For each row of §2's table, replace
   `text_input(hint, value)` with
   `snora::design::text_input(&tokens, value, arama_theme::direction())`
   and `.hint(hint)` where it has one, keeping every other method as it
   is.
   - Remove the `iced::widget::text_input` import each file no longer
     needs.
   - **The header's field keeps no hint**, as today.
2. **Focus by id, unchanged.** Every T105 test passes unchanged, in
   particular:
   - the filter's ✕ → focus on the filename filter;
   - *Prune* → focus on *Target*;
   - the Cache page's refresh and *Stop* → focus on *Filter by path*.
   - **If one fails, stop and report it** with the test's output: it would
     mean snora's field does not answer `focus(id)` as its doc says, and
     the architect writes to snora.
3. **Tab, unchanged.** Run the Tab-stop inventory on `main` and on your
   commit. Each field is exactly one stop, in the same place. **List every
   changed row, and why.**
4. **Keys in a focused field.** Headless tests, with the filename filter
   focused and the gallery holding a current item:
   - ← and → move the caret, publish no gallery message, and leave the
     current item unchanged;
   - ↑ and ↓ leave the current item unchanged;
   - Enter in the header's field and in the Cache directory field
     publishes the same message as today (`Internal::Submit`,
     `Internal::CachePressed`).
5. **What a reader sees, measured** (`scripts/gui-session.sh`, the release
   build, 1280 × 720, Light and Dark presets, the setup screen skipped):
   - **The edge at rest** of each field, against the page: at least 3:1.
     Give the pixels you read and the ratio.
   - **The edge when focused:** the colour and width of the ring on an
     enabled button beside it (*Prune*, the refresh button). Give both.
   - **The hint, empty field:** in italic, at the muted level, at least
     4.5:1, in English; **upright, and drawn**, in Japanese (snora's doc
     warns that iced draws an italic Japanese hint not at all; a missing
     hint is a defect: report it).
   - **A typed value** starts after the room, and nothing moves between
     empty, typed and focused: give the value's left edge in each.
   - ***Prune*'s target at its fixed 120 px:** type `100000`; say whether
     it fits after the room, and give the visible width. Do not widen it
     here; if it does not fit, report it for T098.
   - **At Larger text (150 %):** the same edge and focus captures for the
     Cache page.
6. **Fields named only by their hint.** In the package, a table of the five
   fields: the name a reader has for each when it holds a value (a label
   beside it, the button beside it, or nothing), and the label you would
   propose. **Change nothing**; the architect carries it to T097 and T098.
7. **`CHANGELOG.md` `[Unreleased]`:** text fields have a clearer edge,
   show focus the way buttons do, and show their hint in italic. Plain
   words, as the existing entries are.

## 7. Required tests

- §6.4's key and Enter tests.
- Every T105 focus test, unchanged (§6.2).
- The Tab-stop inventory and the layout matrix on `main` and on the
  commit, with every changed row explained (§6.3).
- **Gates, run locally** (through `scripts/guarded-run.sh`, one at a time),
  with `ARAMA_DATA_HOME` and the four `XDG_*` homes in `.git-exclude/tmp/`:
  - `cargo fmt --all --check`;
  - `clippy --all-targets -D warnings` and the tests for the crates this
    task changes;
  - the untranslated strings check;
  - the test-layout check.

  **The rest is CI's:** `test --workspace`, `audit`, `deny`, the MSRV check,
  and the native smoke on macOS and Windows.
- **The local resource rules apply:** half the cores, `nice 19`,
  `ionice -c3`, one heavy run at a time. Report each heavy run's duration
  and peak temperature.

## 8. Required documentation updates

- `CHANGELOG.md` (§6.7).
- Doc comments in the three view files that describe iced's field, if any.
- Nothing in `docs/src/users/`, unless a page describes how a field looks.

## 9. Acceptance criteria

- **No `iced::widget::text_input` is left in arama's views;** all five
  fields are `snora::design::text_input`, with `arama_theme::direction()`.
- **Behaviour unchanged:** every T105 test passes unchanged; each field is
  one Tab stop in the same place; the same messages on input and Enter;
  arrows in a focused field stay in it.
- **Seen and measured:** every field's edge at least 3:1 at rest; focused,
  the ring's colour and width; the hint italic in English and drawn,
  upright, in Japanese; nothing moves between empty, typed and focused.
- **Recorded, not changed:** §6.6's table, and *Prune*'s target width.
- **Gates:** every gate green.

## 10. Prohibited shortcuts

- A `style` on a field, or any colour of arama's on it.
- A label added or a hint reworded (§5).
- Widening *Prune*'s target, or any field, to make a value fit.
- Changing a T105 test's expectation, or the Tab-stop inventory, without
  §6.2's and §6.3's report.
- `LayoutDirection::Ltr` written at a call site.
- Running any arama binary except through `cargo test`, `cargo run` or
  `scripts/gui-session.sh`; never by name or glob from `target/`.
- Describing a capture from the guide instead of from the pixels.

## 11. Module boundaries

- `crates/ui/layout` (the header's field), `crates/ui/main` (the Cache
  page's three, the Explorer's one).
- Tests in `app/src/core/tests` and the crates' own `tests.rs`.
- No change to `crates/theme`, `crates/ui/widgets`, the engine or the
  cache.

## 12. Compatibility constraints

- Rust 1.94 and iced 0.14 unchanged; snora 0.77 → 0.78 (§6.0) and nothing else.
- Linux is observed here; macOS and Windows build and run their native smoke
  in CI (the architect watches them after pushing).
- No setting and no stored data changes.

## 13. Security constraints

None new. The usual isolation applies: nothing is written outside
`.git-exclude/tmp/`.

**The captures and logs show no user name, home path or e-mail address.**
- The header's and the Cache page's fields show folder paths: use a fixture
  under `.git-exclude/tmp/`, and redact the path before a capture is kept.
- Skip the setup screen before any capture.
- Redact cargo's absolute paths in kept logs.
- View every capture before it is kept.

## 14. Known risks

- **The room moves the text 22 px to the right** in every field. A row
  near full may no longer fit (*Prune*'s row, at 760 × 520 or Larger).
  Report it; do not squeeze.
- **A Japanese hint may not draw** if iced is asked for an italic it
  cannot give; snora says it draws such a hint upright. §6.5 checks it.
- **A headless test that finds a field by its placeholder** may need its
  selector changed. Report each, with why, before changing it.
- **A newer snora may be released during the task.** Finish on 0.78.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Are all five fields snora's? | machine | the diff; `grep` for `text_input(` in arama's views: only `design::text_input` |
| Does focus by id still work? | unit | every T105 test, unchanged |
| Is Tab unchanged? | headless | the Tab-stop inventory, before and after |
| Do keys stay in a focused field, and Enter still submit? | unit | §6.4's tests |
| Can a reader see the field, its focus and its hint? | real UI | §6.5's measured ratios and captures, two presets, en and ja, 100 % and Larger |
| Does anything move? | real UI | the value's left edge, empty, typed and focused |
| Which fields need a label? | review | §6.6's table |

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
