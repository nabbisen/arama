> **AUTHORIZED by the project owner, 2026-12-07** (*"T095 is accepted."*),
> including the two departures below. Written by the architect as the first
> task of 0.45.0, under [RFC 055](../proposed/055-page-layout.md) §1, §2, §4,
> §5 and §7 (owner, 2026-12-07: *"Accepted."*). Accepting the RFC did not
> authorize this task; this banner does.
>
> **When to start:** after 0.44.0 is tagged (T101, then the 0.44.0 release
> candidate; owner, 2026-12-08, moved T101 into 0.44.0). Start from current
> `main`. One task at a time. T096, T097 and T098 each convert pages with what this task builds.
>
>
> **Added 2026-12-15, authorized by the owner** (*"Yes. Authorized."*):
> **room for the focus ring in every scroll area** (§6.2 `scroll_area`, §6.6's
> fifth rule). T101 (review 203) found that a scroll area clips the ring of a
> control at its edge: the gallery was fixed there by hand, and four more were
> found (the Cache list, the *Similar pairs* list, the Settings page, the media
> focus strip). One rule in the foundation fixes them all, instead of four
> separate fixes.
>
> **Added 2026-12-22, with the owner's authorization of the 0.45.0 order**
> (*"Authorized. Revise it."*): **this task starts after T102 (now snora
> 0.74), T108 (snora 0.77; added 2026-12-23, retargeted 2026-12-24 and 2026-12-27, owner: *"Yes."*), T106
> (snora's text input), T107 (packaging checks in CI; added 2026-12-23,
> owner: *"Yes."*) and T109 (Store submission from the tag; added
> 2026-12-26, owner: *"Yes."*)**, so the foundation is measured on
> the controls arama keeps. Two consequences:
> - The `LayoutDirection` each helper takes is `arama_theme::direction()`,
>   which T102 adds; no helper writes `Ltr`.
> - From 0.74, a control with words is wider by 1.25 em + 2 px on each side
>   (room for the disabled slash): 39 px at arama's 14 px labels. snora cuts
>   one word wider than its room on a control, a tab label, a breadcrumb, a
>   menu item and the header's title. RFC 055 §1,
>   principle 6 (a path is shortened in the middle, never cut silently)
>   stands; T102 §6.9 lists where arama puts a path into one of these.
>
> **Added 2026-12-23, from review 207 (T102):** **the layout matrix must
> measure the same alone and in the full test binary** (§6, item 7, first
> bullet). In T102, the Settings tab row at `ja / 760×520 / Larger` failed
> 5 times in 5 when `settings_page` ran alone, but only 3 times in 7 in the
> full `arama` test binary. A check that misses what it exists to find
> cannot carry this task's new rules.
>
> **Two places where this handoff departs from the RFC's wording, confirmed by
> the owner with the authorization** (RFC 055 §2 and §4 now say the same):
> 1. **The module is `arama_theme::rhythm`, not `arama_theme::space`.** Views
>    already import iced's `space()` widget; a module of the same name beside it
>    is easy to misread (`space::row_gap()` next to `space()`). The name is the
>    RFC's own first principle, *"One rhythm"*.
> 2. **The Cache page's footer does not repeat the cache totals** (RFC 055 §2
>    says it shows them). The page already shows them, in its summary line
>    (directories, files, total size), and principle 7 says *"one piece of
>    information has one place on a page"*. The Cache footer shows the F6 hint
>    only, like Settings.

# T095 Handoff — the layout foundation: one rhythm, a page frame, a measured form, and checks that only let it get better

## 1. Purpose

Build what every later layout task uses, and the checks that hold every page
to RFC 055's rules from now on:

- **`arama_theme::rhythm`**: snora's spacing tokens, named for their use. A view
  never writes a number.
- **`arama_ui_widgets::layout`**: `page`, `section`, `form` and `form_row`.
  The form's label column is **measured**, in the current language and text
  size, and the labels go above their controls when the two cannot fit side by
  side.
- **The footer by page:** each page decides what the footer shows (#10).
- **A guard against literal spacing and unexplained fixed sizes** (§5.5), in
  CI.
- **Four new matrix rules** (§5.1–§5.4), in the headless matrix that already
  runs on every CI run.
- **Two lists of today's failures, which may only shrink,** and must be empty
  before 0.45.0 is tagged.

No page is converted here, except the footer. T096 (Settings), T097 (Explorer)
and T098 (Cache, Setup, the dialogs) convert their pages and remove their own
entries from the lists.

## 2. Background

- **RFC 055's inventory:** 81 literal `spacing`/`padding` values in 19 files,
  with 12 distinct values, and no use of snora's spacing tokens
  (`Spacing { xs 4, sm 8, md 12, lg 16, xl 24, xxl 32 }`). The architect's
  count on 2026-12-07: 84 `spacing(`/`padding(` calls in 19 files under
  `app/src` and `crates/ui`, outside test files. This task's guard produces
  the exact figure (§6.5).
- **The footer** is built once, in `app/src/core/view.rs` (around line 210),
  and drawn by `crates/ui/layout/src/footer/view.rs`. It shows the selected
  path, *Thumbnail size*, the file and directory counts and the F6 hint on
  every page. T100 (review 201, R6) already gates the indexing wait reason to
  the Explorer with an exhaustive `match self.nav_page`. Its literals:
  `.spacing(10)`, `.spacing(30)`, `.spacing(6)`, `.padding([10, 20])`.
- **The headless matrix** is `app/src/core/tests/layout_matrix.rs` (RFC 053,
  T074, T063): every language × theme × window size × text size, one
  render per combination. Its states include `setup_wizard`, `gallery_empty`,
  `settings_page` and `cache_page`. It checks one property today (text not
  clipped by the window), and keeps a `KNOWN_LAYOUT_DEFECTS` list (empty) whose
  entries are asserted to still fail. RFC 053 §2.5 gives the whole matrix a
  60 s budget on the `tiny-skia` backend.
- **The label column (RFC 055 Q1, as accepted):** measured in layout, never a
  number. iced 0.14's `table` measures a `Shrink` column, but **it cannot put a
  label above its control when the two do not fit**, which Q1 requires at the
  760 × 520 minimum with Larger text in Japanese. So the form is a small widget
  of arama's own, with a two-pass layout. That needs iced's `advanced` feature
  (`iced::advanced::Widget`). **This task may enable it** on the workspace
  `iced` dependency. It adds no crate (the module is in `iced` itself), and
  `cargo deny` sees no change. Today only the tests reach `iced::advanced`,
  through `iced_test`.
- **The reading width (Q1):** 45 times the body text size, so 720 logical px at
  Default (body 16 px), and wider at the larger text sizes. Forms and prose
  start at the margin; they are not centred.
- **The checks already beside this one:** `scripts/check-untranslated-strings.sh`
  (its own workflow, `.github/workflows/untranslated-strings.yaml`), and
  `scripts/check-inline-test-modules.py` (T092, in `test-layout.yaml`).

## 3. Applicable RFC and requirements

[RFC 055](../proposed/055-page-layout.md): §1 (principles 1–4, 7, 8), §2
(the frame, the footer), §4 (how it is built), §5.1–§5.5 (proof), §6 Q1 (the
reading width and the label column, as accepted), §7 (the known-failure lists).
[RFC 053](../done/053-headless-layout-matrix.md) (the matrix; its §2.5 budget).
[RFC 054](../done/054-keyboard-reach.md) §3.1 (Tab order follows reading
order). The handoffs README rules: isolation; binaries only through
`cargo test`, `cargo run` or `scripts/gui-session.sh`; tests in their own
files (T092).

## 4. Change scope

- `crates/theme/src/lib.rs` and a new `crates/theme/src/rhythm.rs`
- a new `crates/ui/widgets/src/layout.rs` and `crates/ui/widgets/src/layout/`
  (the helpers and the form widget), and `crates/ui/widgets/src/lib.rs`
- `Cargo.toml` (`advanced` on the workspace `iced` dependency, if §6.3 needs
  it), `Cargo.lock` only if it changes
- `crates/ui/layout/src/footer/view.rs`, `crates/ui/layout/src/footer.rs`
- `app/src/core/view.rs` (where the footer is built)
- `app/src/core/tests/layout_matrix.rs`, and new test files beside it
- new: `scripts/check-layout-literals.py`, its known list (§6.5), and
  `scripts/check-known-lists-only-shrink.sh` (§6.7)
- a new workflow `.github/workflows/layout-rules.yaml`
- `docs/src/dev/testing.md` (the new rules, the lists, how to remove an entry)
- `CHANGELOG.md`, under `[Unreleased]`

## 5. Explicit non-change scope

- **No page is converted** to the helpers, apart from the footer. No Settings,
  Explorer, Cache, Setup or dialog layout changes. Those are T096–T098, and
  their failures go on the lists.
- **No text that may not fit is shortened.** The path shortened in the middle
  (#9) is T097. Toasts above the footer (#13) are T097.
- **No new colours, typography or icons** (RFC 055 §8). Text and icon sizes
  (`.size(…)`) are not spacing, and the guard does not check them.
- **No change to snora's tokens.** Arama reads `tokens().spacing`; it does not
  set it.
- No right-to-left layout. The helpers take a `LayoutDirection`, so it stays
  possible (RFC 055 §8).

## 6. Required implementation

1. **`arama_theme::rhythm`.** Functions that read `tokens().spacing` and name
   the use. Each has a doc comment saying where it is used:

   | Function | Token | Use (RFC 055 principle 1, §2) |
   |---|---|---|
   | `page_margin() -> iced::Padding` | top `lg`, start and end `xl`, bottom `lg` | the page frame |
   | `section_gap() -> f32` | `lg` | between sections |
   | `row_gap() -> f32` | `md` | between a form's rows |
   | `group_gap() -> f32` | `sm` | between the controls of one group |
   | `tight_gap() -> f32` | `xs` | inside one control (an icon and its label) |
   | `reading_width() -> f32` | 45 × the scaled body text size | the widest a form or prose may be |

   - The bottom margin is not in RFC 055 §2. It is `lg`, the top's, so the
     last row never touches the footer.
   - `reading_width()` follows the text size: 45 × `arama_theme::body_size()`,
     which is already scaled. A test checks it at every `TextScale`.
   - **Nothing else.** If a later page needs a use that is not here, its task
     adds one named function, with its reason. A view never computes a gap
     (`row_gap() * 2.0`).
   - **`focus_room()`**: the room a focus ring needs outside its control,
     `tokens().focus.ring_offset` (the ring's **outer** edge, measured from
     the control's bounds; not `ring_offset + ring_width`). It grows with
     the text size once T102 scales the ring.
2. **`arama_ui_widgets::layout`.** Each helper takes `&Tokens` (or reads
   `arama_theme::tokens()`), and a `LayoutDirection`; none knows any page.
   - **`page(width: PageWidth, blocks)`**, with
     `enum PageWidth { Reading, Full }`: the frame's margin, the blocks
     `section_gap()` apart, and **the page's one scroll area**. `Reading` caps
     the content at `reading_width()`, starting at the margin; `Full` uses the
     whole width (the gallery, the cache table). The two-variant enum is there
     so that a reader of a page's code sees which it is; no `bool`.
   - **`section(title, content)`**: a heading in the title role, then the
     content, `row_gap()` apart.
   - **`form(rows)` and `form_row(label, control)`**: §6.3.
   - **`scroll_area(id, content)`**: a scrollable whose content is inset by
     `focus_room()` on every side, so the ring of a control at any edge is
     inside the viewport, whichever edge it is scrolled to. `page()`'s scroll
     area is one. **Every scrollable in arama's views is one**, and nothing
     else: §6.5's guard fails a bare `scrollable(` outside this module.
     - **Convert the gallery** in this task. T101's hand-made inset
       (`container(grid).padding(arama_theme::tokens().focus.ring_offset)`,
       outside `GRID_WIDTH_SENSOR_ID`) becomes `scroll_area`, and the width
       sensor still measures the inset grid. T101's ring tests must still pass
       unchanged.
     - **The other four** (the Cache list, the *Similar pairs* list, the
       Settings page, the media focus strip) are converted by the tasks that
       own those pages: T096 the Settings page, T098 the rest. Until then they
       are on the guard's known list and on the matrix's (§6.7).
   - **Measurable by the matrix:** `page` gives each block a widget id
     (`"page-block-0"`, `"page-block-1"`, …) and `form` gives each row's control
     one (`"form-control-0"`, …). The ids exist for §6.6's rules; nothing else
     reads them. Name them in one place, as constants beside the helpers, and
     have the tests use the same constants.
3. **The form's label column, measured.** A widget of arama's own (§2), with a
   two-pass layout:
   - Pass 1 measures every label at the limits it is given. The column is as
     wide as the widest label; the controls start at that width plus
     `group_gap()`.
   - **If the widest label and the narrowest control's minimum do not fit
     side by side** in the width the form is given, every label goes above its
     control, in one column. Decide from the measured widths, never from a
     window-size breakpoint. Nothing is clipped, and nothing scrolls sideways.
   - **Tab order is reading order** (RFC 054 §3.1): the widget forwards
     `operate` to each row's label and control in order, so `traverse`,
     `focus(id)` and `find_focused` reach every control inside a form.
   - **Stop and report** before going further if the form needs more of
     `iced::advanced` than `Widget` (layout, draw, operate, update, mouse
     interaction, overlay) and its tree, or if a control inside it loses
     keyboard input.
4. **The footer by page.** `Footer::view` takes what the page wants it to show,
   as a type the footer crate owns:

   ```rust
   pub enum FooterPage<'a> {
       Explorer { pending_indexing_wait_reason: Option<&'a str> },
       Cache,
       Settings,
   }
   ```

   - **Explorer:** as today: the wait reason, the selected path, *Thumbnail
     size*, the counts, the F6 hint.
   - **Cache and Settings:** the F6 hint only. Neither *Thumbnail size* nor the
     counts mean anything there (#10). Cache's totals are on the page already
     (banner, item 2).
   - `app/src/core/view.rs` maps `NavPage` to `FooterPage` with an
     **exhaustive** `match`, replacing T100's `footer_wait_reason` match. A wait
     reason can then only reach the Explorer's footer: the type has nowhere
     else to put it.
   - The footer's own literals become `rhythm` calls. That removes the footer
     from the guard's list (§6.5).
   - T100's `wait_reason_appears_exactly_once_per_page` test must pass
     unchanged.
   - The setup wizard's footer, if it has one, is unchanged; say what it shows.
5. **The guard: no literal spacing, no unexplained fixed size** (RFC 055 §5.5).
   `scripts/check-layout-literals.py`, Python 3 standard library only, like
   `scripts/check-inline-test-modules.py`.
   - **Where:** every `.rs` file under `app/src` and `crates/ui/*/src`, except
     test files (`tests.rs`, and anything under a `tests/` directory), as
     `scripts/check-untranslated-strings.sh` excludes them.
   - **What it reads:** every call of `.spacing(`, `.padding(`, `.width(` and
     `.height(`. **Take the whole argument by matching the parentheses**, across
     lines; do not match lines with a regular expression. A call split over
     three lines is the same call.
   - **`.spacing(…)` and `.padding(…)` pass** only if the argument is a call into
     `rhythm` (`rhythm::row_gap()`, `arama_theme::rhythm::page_margin()`), or
     is exactly `0` (no gap is not a gap). Anything else fails: a number, a
     named constant (the gallery's `SPACING` counts), a local variable, or
     arithmetic.
   - **`.width(…)` and `.height(…)` pass** if the argument is `Fill`, `Shrink`,
     `FillPortion(n)` (with or without `Length::`), or a `rhythm` call. Anything
     else fails, **unless** the file and the argument are in the script's
     allow-list, each entry with its reason (for example: a thumbnail is as
     large as the slider says).
   - **`scrollable(` outside `arama_ui_widgets::layout` fails** (§6.2
     `scroll_area`), counted like any other failure.
   - **The known list.** Today's views fail by the dozen. They are listed in
     `scripts/layout-literals-known.txt`, one line per file:
     `<repo-relative path> <count>`. The script fails if a file has **more**
     failures than its line says (something was added), **fewer** (something
     was fixed: lower the number in the same change), or any failure and no
     line. So the list is always exact.
   - **Output:** each failure as `path:line: <the call>`, then a total.
   - The script's header says what it catches and what it cannot, as
     `check-untranslated-strings.sh` does.
6. **The matrix's five rules** (RFC 055 §5.1–§5.4 and §5.6). Checked on the same render
   the matrix already makes for each combination; no second render.
   - **One left edge (§5.1):** on each page state, every `page-block-N` starts
     at the page's start edge plus `page_margin()`'s start.
   - **No clipped text, extended (§5.2):** text cut by **its own container**,
     not only by the window, fails. Prove it on #4 (*Settings*, the similarity
     value read as "0.8"): that case must appear as a known failure for T096.
     **The footer's path** must end in "…" when it does not fit (#9); that is a
     known failure for T097.
   - **The page uses the window (§5.3):** the page's content is at least the
     window minus the rail and both margins wide, up to `reading_width()` for a
     `Reading` page.
   - **The label column (§5.4):** in a form, every `form-control-N` starts at
     the same x, or, where the form stacks, every label is above its control.
   - **Room for the ring (fifth rule, added 2026-12-15):** in each state, for
     each scroll area, focus the **first** and the **last** focusable control
     in it (Tab, or Shift+Tab from the end), let it scroll into view, and
     check that the control's bounds grown by `focus_room()` lie inside the
     scroll area's viewport, on every side. Today's failures (the four in
     §6.2) go on the known list by name, with their owning task.
   - **A page that is not built with `page()`** has no `page-block-N`. That is
     a failure of §5.1 and §5.3, named as *"not on the page frame"*, not a pass
     with nothing to check.
   - **The five rules apply to the page states** (`setup_wizard`,
     `gallery_empty`, `settings_page`, `cache_page`, and any page state added
     later). The dialog and toast states keep property 1, §5.2 and room for the ring (the *Similar pairs* list and the media focus strip are in dialogs). Say
     which states got which rules.
   - **Time:** report the matrix's wall time before and after. RFC 053 §2.5's
     60 s budget holds.
7. **The matrix's known list, which may only shrink.**
   - **First, make the matrix measure the same alone and in the full
     binary** (banner, 2026-12-23).
     - *What it is not:* a race inside one measurement. Re-measuring in
       the same process gave identical results every time.
     - *The first suspect:* the process-wide `font_system`
       (`iced::advanced::graphics::text::font_system()`) holds the system's
       fonts plus whatever fonts other tests in the binary loaded, in the
       order they ran. The face that shapes "概要" may then depend on that
       order.
     - *What to do:*
       - say which face shapes it alone and which in the full binary;
       - make the matrix independent of what other tests did, for example
         by loading its fonts first and explicitly, or by giving it a test
         binary of its own;
       - add a test that fails if the two disagree.
     - *If the cause is elsewhere:* report it with the evidence before
       changing anything.

   Replace
   `KNOWN_LAYOUT_DEFECTS` with a committed data file beside the matrix (for
   example `app/src/core/tests/layout_known_failures.txt`), read with
   `include_str!`. One line per failure: `<rule> <state> <owning task>`.
   - **Each entry is asserted to still fail** in at least one combination, as
     today. A fixed entry must be removed in the change that fixes it.
   - **Unlisted failures fail the test.**
   - **`scripts/check-known-lists-only-shrink.sh`** compares both lists (this
     one and §6.5's) with the same files at a base commit: no new line, and no
     count that went up. On a pull request the base is the target branch's
     merge base; on a push to `main`, the previous commit. A list that grew
     fails CI, whatever the tests say.
   - **Release gate:** both lists must be empty before 0.45.0 is tagged.
     Record that in `docs/src/dev/testing.md`; T099 checks it.
8. **CI.** `.github/workflows/layout-rules.yaml`, on push to `main` and on
   pull requests, like `untranslated-strings.yaml`: §6.5's guard and §6.7's
   shrink check. The matrix's rules run where the matrix already runs (the
   workspace tests). Check out with enough history for the base commit
   (`fetch-depth: 0`, or fetch the base).
9. **`CHANGELOG.md` `[Unreleased]`:** the footer shows *Thumbnail size* and the
   file counts on the Explorer only. Developer-facing: the layout rules and
   their checks.

## 7. Required tests

Headless, in the test layout T092 established (`tests.rs` and `tests/`; no
inline modules; files named for what they check, not for a task number).

- `rhythm`: each function returns its token, at every preset; `reading_width()`
  at every `TextScale`.
- `page`: `Reading` caps at `reading_width()` from the margin; `Full` does not;
  the blocks are `section_gap()` apart; one scroll area.
- `form`, the side-by-side case: in English and Japanese, at every text size,
  every control starts at the same x, and that x is the widest label plus
  `group_gap()`. **A label made longer moves every control**, which is what
  proves the column is measured.
- `form`, the stacked case: at 760 × 520, Larger text, Japanese, each label is
  above its control, and nothing is clipped. **At a width where both fit, the
  same form is side by side**, which proves it is decided by measurement.
- `form`, keyboard: Tab reaches each control in a form in reading order
  (`find_focused` after each `traverse`).
- The footer: Explorer shows the slider and counts; Cache and Settings do not.
  T100's wait-reason test unchanged.
- The guard: a test fixture for each of its cases (a multi-line call, a
  constant, `0`, `FillPortion(3)`, an allow-listed size, a file over and under
  its count). Run it from a test or a small script check in CI; say which.
- `scroll_area`: a control at each edge, focused, has its ring inside the
  viewport, at Default and Larger text, in light and high contrast; scrolled
  to the end, the last control's ring is inside too.
- The matrix, determinism: one combination known to fail at a size
  (a plant, not committed) fails both alone and in the full binary, in
  5 runs of each. Report the runs.
- The matrix: each of the five rules **fails on a plant** in a scratch
  worktree, and the plant is not committed (an extra 20 px margin on one
  block; a fixed-width form label column; the gallery's `scroll_area` without
  its inset). Report the failure messages.
- Gates, all `--locked`: `fmt --check`, `check`, `clippy --all-targets -D warnings`,
  `test` of the changed crates (with `ARAMA_DATA_HOME` and the four `XDG_*`
  homes in `.git-exclude/tmp/`), `audit --deny warnings`, `deny check`, T066's
  script, the untranslated strings check, the test-layout check, and the new
  guard.
- The local resource rules apply: one heavy run at a time, through
  `scripts/guarded-run.sh`, at half the cores, `nice 19` and `ionice -c3`.
  Report each heavy run's duration and peak temperature. The full workspace
  suite and the 1.94 check are left to CI.

## 8. Required documentation updates

- `docs/src/dev/testing.md`: the five rules, the guard, the two lists, how a
  task removes its own entries, the release gate.
- Doc comments on `rhythm` and each helper: what it is for, with RFC 055's
  principle number.
- `CHANGELOG.md` (§6.9). Nothing in `docs/src/users/`.

## 9. Acceptance criteria

- `rhythm` and the five helpers (with `scroll_area`) exist, take tokens and a direction, and know no
  page.
- The form's label column is measured, and stacks by measurement; Tab order
  inside a form is reading order.
- The footer shows each page's own status; the wait reason can only reach the
  Explorer's footer, by type.
- The guard runs in CI; its known list is exact; the footer is not on it.
- The five rules run on every page state in the matrix, on the same render,
  within the 60 s budget. Each one fails on a plant.
- Every scrollable is a `scroll_area`, or is on both known lists with its
  owning task; the gallery is converted, and T101's ring tests pass
  unchanged.
- Both lists hold today's failures by name, with their owning task, and CI
  fails if either grows.
- All gates green.

## 10. Prohibited shortcuts

- **A number anywhere for the label column**, or a breakpoint on window width
  for stacking.
- Converting a page (T096–T098), or fixing a failure that belongs to one.
  Record it on the list with its task.
- Writing a list entry for something that does not fail today. Every entry is
  asserted to fail.
- A regular expression over single lines for the guard (§6.5).
- Passing `.spacing(SOME_CONST)` because the constant holds a token's value.
- Exempting a whole file from the guard instead of listing its count.
- An `#[allow(dead_code)]` on a helper. If clippy flags an unused public
  helper, report it; do not hide it.
- Running any arama binary except through `cargo test`, `cargo run` or
  `scripts/gui-session.sh`; never by name or glob from `target/`.

## 11. Module boundaries

- `crates/theme`: `rhythm` only.
- `crates/ui/widgets`: `layout` only. It depends on `arama_theme` and snora,
  never on `arama_ui_main` or the app.
- `crates/ui/layout`: the footer.
- `app/src/core`: the footer's call site and the tests.
- No change to the engine, the cache, i18n strings (except any the footer needs),
  or any page's view.

## 12. Compatibility constraints

Rust 1.94; iced 0.14 (with `advanced`, §2); snora 0.69 (T101). Linux, macOS and
Windows build in CI. The guard and the shrink check need only Python 3 and
`git`, on the Ubuntu runner.

## 13. Security constraints

None new. The usual isolation for every run: nothing written outside
`.git-exclude/tmp/`. If captures are taken, they show no user name, home path
or e-mail address (RFC 055 §7).

## 14. Known risks

- **The two-pass form is the hard part.** If measuring the labels needs the
  text's shaping in a way iced 0.14's `Widget::layout` does not give, stop and
  report with what you tried (§6.3).
- **The matrix's time.** Four more rules on the same render should cost little;
  if the 60 s budget is at risk, report it before cutting combinations.
- **iced's ids on containers** may not be visible to the test selector for
  every widget kind. If a block cannot carry an id, wrap it in a `container`
  that can, and say so.
- **The shrink check on the first run** has no list at the base commit. It
  passes when the file is new, and says so in its output.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Does `rhythm` name the tokens, and scale the reading width? | unit | §7's tests |
| Is the label column measured, and stacked by measurement? | headless | §7's side-by-side and stacked tests, and the longer-label test |
| Does Tab reach every control in a form, in order? | headless | §7's keyboard test |
| Does the footer show each page's own status? | headless, real UI | §7's footer test; one capture each of the Explorer, Cache and Settings footers (fixture path, no home path) |
| Does each rule catch what it is for? | headless | the five plants' failure messages |
| Are the lists exact and today's? | machine | both lists, each entry with its owning task; the guard's total vs the architect's 84 |
| Can a list grow unnoticed? | machine | the shrink check failing on a plant that adds a line |
| Is the budget kept? | machine | the matrix's time before and after |

### 15.2 Deliverables

The commit, and the rows above, observed.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point` section:
the commit, the `git show` command, and full repo-relative paths, one per line,
to the evidence files. Report observed output; a check not run is recorded as
not run. You cannot push: report the commit, and the architect pushes.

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
