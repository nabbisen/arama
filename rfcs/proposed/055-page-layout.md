# RFC 055: Page layout — one frame, one rhythm, nothing cut or repeated

**Status:** **Accepted by the project owner, 2026-12-07** (*"Accepted."*),
including the answers to Q1–Q5 in §6 and the task list in §7. Written
2026-12-02 by the architect; the owner authorized writing it and making it the
theme of 0.45.0 (*"Yes. Authorized."*). Acceptance of this RFC is not
authorization of its tasks; each task in §7 needs its own banner.

**Revised the same day**, after the owner asked for a careful review against
the two fundamental principles. §9 lists what the review changed, and why. The owner answers Q1–Q5.

**Raised by:** the owner, 2026-12-02: *"As long as I saw, the view layouts were
ugly. Elements were not arranged neatly in the space."*

**Relates to:**
- [RFC 053](../done/053-headless-layout-matrix.md): the layout matrix, which
  this RFC extends with new assertions;
- [RFC 052](../done/052-text-size-and-reach.md): text size;
- [RFC 054](../done/054-keyboard-reach.md): keyboard reach (Tab order follows the
  layout);
- [RFC 051](./051-flatpak-distribution.md): Flathub. The store screenshots are
  taken after this RFC lands.

## Summary

arama has no layout rules. Each view picks its own numbers:

- **81 literal `spacing`/`padding` values in 19 files, with 12 distinct
  values** (0, 2, 4, 5, 6, 8, 10, 12, 15, 20, 30, 40).
- **No use at all of snora's spacing tokens**
  (`Spacing { xs 4, sm 8, md 12, lg 16, xl 24, xxl 32 }`).
- **Fixed sizes left over from earlier designs.** The worst is Settings, which
  is still the 600 × 400 box it was when it was a dialog.

The result, seen in the 2026-12-01 real-window captures (Light, English,
1042 × 1144 logical):

| # | Where | What a user sees | Cause |
|---|---|---|---|
| 1 | Settings | the whole page is a 600 × 400 box with its own scrollbar; two-thirds of the window is empty; *Text size* is behind the scrollbar | `settings_dialog/view.rs`: `.width(600).height(400)` |
| 2 | Settings | the four tab buttons look identical, so nothing says which tab is open | every tab is `control(…).style(primary)` |
| 3 | Settings | Language, Theme and Text size choices each start at a different x | each row is `row![label, group]`, with no label column |
| 4 | Settings | the similarity value reads "0.8" (it is 0.86) | the row is wider than the 600 px box |
| 5 | Settings → File system | "1816.3 GB/3722.0 GB", with no label, then a red button | no label, and no grouping |
| 6 | Explorer | the folder field and *Similarity pairs* start at one x; the filter, the path line and the gallery at another | the header row has no page margin; the row under it has 20 px (`app/src/core/view.rs`) |
| 7 | Explorer | the folder path appears twice (in the field, and as a line under the filter) | two views each show it |
| 8 | Explorer | the gallery stops at about 60% of the width, leaving a ragged band | fixed thumbnail columns, aligned to the start |
| 9 | every page | the footer cuts the path mid-word ("…/red-squa") with no ellipsis, flush against *Thumbnail size* | `Wrapping::None` with no ellipsis |
| 10 | Cache, Settings | the footer shows *Thumbnail size* and "0 files (1 dirs scanned)", which mean nothing there | the footer is the same on every page |
| 11 | every page | "1 dirs scanned" | no plural form |
| 12 | Cache | a tall empty gap between the prune row and the filter; "MiB" sits off the baseline of its field | literal paddings, and no row alignment |
| 13 | every page | a toast covers the footer's text | the toast and the footer share the corner, with no inset |
| 14 | side rail | "Explorer" and "Settings" touch the edges of the active item's fill | label width against the item's fill (to measure: arama's or snora's) |
| 15 | every page | the vertical gaps between rows differ from row to row | see the 12 values above |
| 16 | Settings, Cache | the cache is managed in two places; *Cache delete* does not say what it deletes | the controls grew where they were first needed |
| 18 | Explorer | at large sizes the thumbnails are blurred | stored at 224 px; drawn at up to 384 × 1.2 |
| 19 | Settings | *Cache delete* can run while indexing writes to the cache | no guard, unlike *Prune* |
| 20 | Settings | the disk figure is for the models' disk, without saying so | measured at `local_dir()`, not the cache |
| 21 | Cache | "Cache footprint: unavailable" while the page is still loading | one word for two states; "Calculating…" while loading, "unavailable" only on failure (T093's walk, 2026-12-03) |
| 17 | Settings, Cache | "Sub dir depth", "Cache this dir" | abbreviations in the labels |

None of this is a single bug. Fixing #1 alone, or #6 alone, leaves the next
page as it was. This RFC sets the rules once (§1), describes each page by them
(§3), and makes the matrix enforce them (§5), so a new view cannot drift.

## 1. Principles

1. **One rhythm.** Every gap and every inset is a snora spacing token. No view
   writes a number:
   - `xs` and `sm` within a control group;
   - `md` between the rows of a form;
   - `lg` between sections;
   - `xl` as the page's own margin.
2. **One left edge.** On every page, the top-level blocks start at the page
   margin and share it. Nothing sits in the margin, and no control pushes a row
   off it.
3. **The page uses the window.**
   - A page fills the window between the rail and the edge, and scrolls as one
     area, its own.
   - No fixed-size boxes inside a page.
   - **Reading content** (forms, prose) keeps a readable maximum width. That
     column starts at the margin; it is not centred.
   - **Collections** (the gallery, the cache table) use the full width.
4. **Forms have a label column.** In a settings-style form, labels sit in one
   column, as wide as the longest label in the current language and text size.
   Every control starts at the same x. A group's options are listed under that
   x, not under their label.
5. **State is visible.** Whatever is selected looks selected: the open tab,
   like the active page on the rail.
6. **Nothing is cut silently, and the important part survives.**
   - A **path** that cannot fit is shortened **in the middle**:
     `/home/…/gallery/red-square.png`. The file name, the part the user
     needs, stays.
   - Other text that cannot fit ends in "…".
   - **The full text is reachable by keyboard**, in the place it comes from
     (for a file, the media focus dialog), not only by a tooltip. A tooltip
     needs a pointer, and RFC 054's first principle is that the keyboard can do
     what the pointer does.
   - A value is never clipped.
7. **Say it once.** One piece of information has one place on a page.
8. **Show only what applies.** A control appears where it has an effect:
   *Thumbnail size* on the Explorer, not on Cache or Settings.
9. **Every number has a name.** A value carries its label and unit, and a count
   has its plural form, in both languages.
10. **A control stays where it is.** It does not move when the state around it
    changes. A user who found it once finds it again in the same place.
11. **Choosing does not surprise.** Moving through options must not change the
    meaning of what the user is reading. So the language changes when it is
    chosen (Enter, or a click), not as the arrows pass over it (§3.1, Q4).

## 2. The frame

Every page has the same frame. The rail and the footer already exist; the body
is what changes.

```text
┌──────┬───────────────────────────────────────────────────────────────┐
│ rail │  ← xl →  page title / page toolbar                             │
│      │          ───────────────── lg ─────────────────               │
│      │          page body (one scroll area)                          │
│      │                                                               │
├──────┴───────────────────────────────────────────────────────────────┤
│ footer: page-specific status                       F6 switches panels  │
└──────────────────────────────────────────────────────────────────────┘
```

- **Page margin:** `xl` (24) on the start and end, and `lg` (16) at the top.
- **The aside toggle** (Explorer only) is the toolbar row's first item, **at the
  margin**, in the same place whether the aside is open or closed (principle
  10). The rows below start at the same margin, so it no longer pushes one row
  off the shared edge (#6). See Q3.
- **The footer** shows each page's own status (#10):
  - Explorer: the file count, the selected path shortened in the middle (#9),
    and *Thumbnail size*;
  - Cache: the F6 hint only. The page already shows the cache totals in its
    summary line, so the footer does not repeat them (principle 7; owner,
    2026-12-07, with T095);
  - Settings: nothing beyond the F6 hint.
- **Toasts** sit above the footer, inset by `lg`, never over it (#13).

## 3. The pages

### 3.1 Settings (#1–#5)

```text
  General   AI   File system   About            ← a tab bar; the open tab is marked
  ───────────────────────────────────────
  Media           [x] Images   [ ] Videos
  Sub-folders     [−]  0  [+]
  Similarity      0.50 ━━━━━━━●━━━━ 1.00   0.86
  Language        [ English            ▾]       ← chosen, then applied (Q4)
  Theme           (•) Light
                  ( ) Dark
                  ( ) High contrast light
                  ( ) High contrast dark
                  High-contrast maps core colours …   ← a note sits under its control
  Text size       (•) Default
                  ( ) Large
                  ( ) Larger                    ← every choice group stacks the same way
  ↑ label column (longest label + md)      ↑ controls start here
```

- **The tabs** are snora's tab bar (`app_tab_bar`), which marks the open tab.
  arama does not imitate it with styled buttons.
- **The 600 × 400 box is removed.** The tab content is the page body: one
  scroll area, as wide as the window allows, up to the reading width (§6 Q1).
- **Language is a `select`, not a radio group** (Q4). Arrowing through a radio
  group applies each option as it is reached. For Language, that switches the
  whole interface, including the labels the user is reading. A user who arrows
  past 日本語 then has to find their way back in a language they may not read.
  Theme and Text size stay radio groups: passing over them is a harmless
  preview.
- **Every choice group stacks vertically**, so all groups share one shape.
- **File system: the cache controls move to the Cache page** (Q5, principle 7).
  Today the cache is managed in two places: *Cache delete* and the disk figure
  are here, and footprint, prune and refresh are on Cache. A user looking for
  one finds half.
  - On the Cache page, *Cache delete* becomes **"Delete all cached data…"**,
    in its own section. A sentence says what it removes (the index and
    thumbnails arama made) and what it never touches (the user's pictures and
    videos). The Confirm dialog repeats both.
  - The disk figure gets a label ("Disk: 1,816.3 GB free of 3,722.0 GB") and
    sits by the cache footprint, where the two are compared.
  - If nothing is left on the File system tab, the tab goes. Settings then has
    General, AI and About.
- **Every label is plain words**, in both languages: "Sub-folders", not "Sub
  dir depth"; "Cache this folder", not "Cache this dir". A user reads words,
  not abbreviations.

### 3.2 Explorer (#6–#9)

```text
  [▸] [ /path/to/folder …………………………………………… ] [Folder]   [Similarity pairs]
  [ Filter by filename … ]  [×]  12 of 240
  ┌─────┐ ┌─────┐ ┌─────┐ ┌─────┐ ┌─────┐ ┌─────┐ ┌─────┐
  │     │ │     │ │     │ │     │ │     │ │     │ │     │   ← columns fill the width (§6 Q2)
  └─────┘ └─────┘ └─────┘ └─────┘ └─────┘ └─────┘ └─────┘
  ↑ one margin: the toggle, the filter and the grid all start here
```

- One toolbar row: the aside toggle at the margin (Q3), the folder field,
  *Folder*, and *Similarity pairs* (with its
  "available when …" note under it while it is off).
- The filter row starts at the same x.
- The duplicate path line goes; the field already shows the path (#7).
- The gallery fills the width (§6 Q2).
- **The grid's geometry has one source.** The number of columns, and each
  cell's place, come from one function. The view draws with it, and T087's
  arrow keys use it (Up and Down move by one row). Two calculations would
  drift, and Down would then land somewhere the eye does not expect.

### 3.3 Cache (#12)

- One toolbar row: the directory field, *Cache this dir*, the filter, and
  refresh.
- *Prune* is its own section, with its label, its field and its unit on one
  baseline.
- The table uses the full width. Its column proportions stay as they are
  (5 : 1 : 1 : 2).
- The totals move to the footer (§2).

### 3.4 Setup and the dialogs

- **Setup:**
  - keeps its centred card (it is a one-time screen);
  - takes the spacing tokens;
  - its primary action (*Download*) comes first in reading order and stands
    out from *Skip*.
- **The dialogs** (Confirm, Media focus, Similar pairs):
  - snora's dialog card;
  - token spacing inside;
  - the actions in one row at the end, the primary one last (snora's
    convention);
  - a dialog's own content scrolls inside the card, never the card itself.

### 3.5 The rail (#14)

- **Answered by snora 0.68.0** (letter of 2026-12-03): a name is now never
  closer than half the rail's gap to its highlight's edge. 0.68.0 also fixes
  the active item's focus ring (our letter of 2026-11-19).
- So #14 is fixed by **upgrading snora 0.65 → 0.68 first in 0.45.0** (T101),
  before T095. The side bar's baselines move with the upgrade, and once, rather
  than again after the layout work.

## 4. How it is built

- **`arama_theme::rhythm`** (named `space` until 2026-12-07; renamed with T095
  because views already import iced's `space()` widget): a small module that
  reads `tokens().spacing` and names the uses (`page_margin()`,
  `section_gap()`, `row_gap()`, `group_gap()`, `tight_gap()`,
  `reading_width()`). A view never writes a number.
  - The names say *why*; the tokens say *how much*.
  - A preset with different density then changes everything at once.
- **Why arama's own, not snora's:** snora 0.65 has form *controls* (checkbox,
  radio group, select, slider) but no page, form or field *layout*. Checked in
  `snora-widgets` and `snora`. So arama builds these, shaped as a design system
  would: they take `Tokens` and a `LayoutDirection`, and know nothing of
  arama's pages. The architect offers them to snora as a proposal (owner's
  decision). If snora adopts them, arama switches, and there is never a second
  design system to keep in step.
- **`arama_ui_widgets::layout`:** three helpers the views share:
  - `page(content)`: the frame's margin, and the one scroll area;
  - `form_row(label, control)` and `form(rows)`: the label column. Its width
    is measured from the labels, and not hard-coded, because the label width
    differs by language and text size;
  - `section(title, content)`.
- **Text that may not fit** uses one helper, which ends it in "…" and attaches
  a tooltip with the full text.
- **The footer** takes its content from the page (§2), not from a fixed list.

## 5. Proof

These extend RFC 053's matrix, which already runs every text size × language ×
theme × window size headlessly on every CI run:

1. **One left edge.** On each page, the x of each top-level block equals the
   page margin. This catches #6.
2. **No clipped text.** This already exists for labels. It is extended to
   values (#4) and to the footer path, which must end in "…" when it does not
   fit (#9).
3. **The page uses the window.** The body's width is at least the window minus
   the rail and both margins, up to the reading width. This catches #1, and the
   next fixed box.
4. **The label column.** In a form, every control's x is the same. This
   catches #3.
5. **No literal spacing, and no unexplained fixed size.** A guard script, beside
   `scripts/check-untranslated-strings.sh`, runs in CI. In `app/src` and
   `crates/ui/*/src`, outside `arama_theme::rhythm`, it fails on:
   - a number, or a named constant, in `.spacing(…)`, `.padding(…)` or
     `space().width/height(…)`. The gallery's `SPACING` constant counts;
   - a fixed `.width(…)` or `.height(…)`, unless it is in the script's short
     allow-list with a reason. For example, a thumbnail is as large as the
     slider says.

   The matrix's §5.3 catches a fixed box the script misses.
6. **Room for the focus ring** (added 2026-12-15 with the owner's
   authorization, from T101's review 203). A scroll area clips the ring of a
   control at its edge. Every scroll area insets its content by the ring's
   reach (`FocusTokens::ring_offset`, its outer edge), through one helper. The
   matrix focuses the first and the last control in each scroll area and
   checks that the ring is inside the viewport; the guard fails a bare
   scrollable outside the helper. This catches the gallery (fixed by hand in
   T101) and four more: the Cache list, the *Similar pairs* list, the Settings
   page and the media focus strip.
7. **Eyes, once:** every page, in English and Japanese, Light and Dark, at the
   launch size and at the minimum size, before and after.
   - The owner reviews these before 0.45.0. Layout is partly taste, and the
     tests can prove the rules but not the taste.
   - The same captures become the store screenshots (RFC 051) at the 0.45.0
     release candidate.

## 6. Questions for the owner

The owner *almost* accepted all five (2026-12-02) and asked for one more careful
review against the two principles. Each answer below was checked against the
code; **"Found"** marks what that check changed.

- **Q1. The reading width for forms (Settings).**
  - Recommended: **45 times the body text size**: 720 logical px at Default
    (body 16 px), and wider at Large and Larger. It starts at the margin, not
    centred. A fixed 720 px would make Larger text wrap sooner. A user who
    chose larger text would get worse line lengths: the opposite of what they
    asked for.
  - **Found: the label column must be measured, not guessed.** Its width is
    the widest label, measured during layout in the current language and text
    size. iced 0.14's `table` already does this for a `Shrink` column. T095
    uses it, or a small form widget with the same two-pass layout if `table`
    cannot drop its header row while keeping Tab order. There is no number in
    the code.
  - **Found: the narrow case.** At the minimum window (760 × 520), with Larger
    text in Japanese, the label column and the controls may not fit side by
    side. Then **each label goes above its control** (one column), decided by
    the measured widths, not by a window-size breakpoint. Nothing is clipped,
    and nothing scrolls sideways.
  - Alternative: no maximum, so forms fill the width.
- **Q2. The gallery's grid.**
  - Recommended: **as many columns as fit at the slider's size; then the cells
    widen to share the leftover, by at most a third**, so the grid reaches both
    margins whenever three or more columns fit.
    - When fewer fit (a narrow window at the largest size), the cells stop at
      a third larger and the rest stays at the end. A thumbnail twice the size
      the user set would not be what the slider says.
    - Gaps stay one token.
    - The slider then means "at least this size, and at most a third more".
  - **Found: the thumbnails are already too small.** Thumbnails are stored at
    224 px (`crates/cache/src/core/thumbnail.rs`), but the slider goes up to
    384 (`env/src/media.rs`), and this display's scale is 1.2. A thumbnail at
    the largest size is drawn about twice its stored size today, and blurred.
    Widening the cells would make that worse. So:
    - thumbnails are stored large enough for the largest cell at a 2× display
      (384 × 4⁄3 × 2 ≈ 1024 is too much on disk; **512 px** covers 1.0–1.33×
      displays at every size and 2× up to the default size). The exact
      figure is measured in T097 against disk use per 10,000 files, and
      reported;
    - the constant's comment ("Standard CLIP model input size") is wrong and
      is corrected. The thumbnail is display-only; CLIP reads the original,
      so similarity results are unaffected;
    - thumbnails made at the old size are regenerated by the cache's own
      versioning, not by asking the user to delete the cache.
  - **Not recommended**, though the first draft proposed it: sharing the
    leftover *between the gaps*. With three pictures in a folder, they would be
    pushed to the far edges with wide gaps, and gaps would jump as the window
    is resized.
  - Alternative: (b) the leftover stays at the end, as today. Plainest, but it
    leaves the ragged band the owner noticed.
- **Q3. The aside toggle.**
  - Recommended: **the toolbar row's first item, at the margin, in the same
    place open or closed** (§2, principle 10).
  - **Found: the code already does this.** The toggle is the first item of a
    header row that spans both the aside and the gallery
    (`app/src/core/view.rs`), so it never moves. **#6's real cause** is that
    the header row has no page margin, while the row under it has 20 px. The
    shared margin (§2) fixes #6; the toggle stays where it is.
  - **Found: its "open" state looks like an action.** When the aside is open,
    the toggle is drawn in the filled primary style: the same look as
    *Folder*, the page's main action. A user reads it as "press me", not "this
    is on". It takes the **selected** look the rail uses for the current page
    (principle 5). Its tooltip's words ("Show folders" / "Hide folders") stay.
  - **Not recommended**, though the first draft proposed it: at the aside's
    edge when it is open, and in the rail's column when it is closed. A control
    that moves when it is used makes the user search for it again.
- **Q4. Language: a `select` instead of a radio group** (§3.1, principle 11).
  - Recommended: **yes.** This changes the control T086 just introduced. Its
    behaviour on the arrow keys is exactly what confuses, so the RFC changes it
    rather than keeping it out of loyalty to the last task.
  - **Found: it does not cost keyboard reach** (RFC 054).
    - snora 0.65's `select` is one Tab stop. Enter, Space or ↓ opens it; ↓ ↑
      Home End move inside; Enter chooses; Escape closes; focus returns to it.
    - The arrows inside need `snora::render`, which arama's view already uses.
    - Nothing is applied until Enter or a click chooses.
    - The tab-stop inventory for General changes by one (two radios become one
      select). The test's count is updated with a reason, not loosened.
  - **Each language is named in itself** (English, 日本語) and never translated,
    so a user can always find their own language, whatever the interface is
    showing.
  - No separate *Apply* button. Choosing is the confirmation; a second step
    would be one more thing to miss.
  - Alternative: keep the radio group.
- **Q5. The cache in one place** (§3.1).
  - Recommended: **move *Cache delete* and the disk figure to the Cache page**,
    rename it "Delete all cached data…", and remove the File system tab, which
    then has nothing left.
  - **Found: the disk figure is for a different folder.** It measures the disk
    holding the **models** folder (`local_dir()`, e.g. `~/.local/share/arama`),
    not the cache (`cache_dir()`, e.g. `~/.cache/arama`). These can be on
    different disks. Beside the cache footprint it would be mislabelled. So on
    the Cache page it **measures the cache folder's disk** and says so: "Free
    on the cache's disk: 1,816.3 GB of 3,722.0 GB". The models' disk stays
    where it is used: Setup, before a download.
  - **Found: delete is not guarded while indexing runs.** *Prune* is disabled
    while a run is active; *Cache delete* is not. Deleting the index while the
    indexer writes to it can lose or corrupt that run's work. On the Cache
    page, delete takes the **same guard as Prune**. While indexing runs, it is
    disabled and the page says why. This is a safety fix, not layout, but the
    move is where it belongs.
  - **Checked: what it deletes.** It empties the cache folder only: the
    thumbnails and the index. The models are elsewhere and are kept, and the
    user's pictures and videos are never touched. The section's sentence and
    the Confirm dialog both say all three. The Confirm dialog already says
    "Your original files are not affected"; "AI models are kept" is added.
  - The Confirm dialog's focus return, today hard-wired to the Settings
    button's id, moves with the button.
  - Alternative: keep them in Settings, but label them.

## 7. Tasks (0.45.0; each needs its own banner)

| Task | Content | Depends on |
|---|---|---|
| T101 | snora 0.65 → 0.69 (the migration guides 0.65 → 0.69; retargeted from 0.68 on 2026-12-07, when 0.69.0 was released); fixes #14, the active rail item's ring, and focus kept on the rail; in 0.44.0, before its release candidate (owner, 2026-12-08). Handoff: `rfcs/handoffs/T101-snora-0.69-handoff.md` | RFC accepted |
| T102 | snora 0.69 → 0.74 (retargeted from 0.72 on 2026-12-22, when 0.74.0 was released), first in 0.45.0, before T095, so the layout work is measured on the snora arama keeps; toasts keep their own time, focus follows the reader's control, the text size grows targets and the ring too, and a disabled control is drawn legibly with a slash; controls with words keep room for it. Handoff: `rfcs/handoffs/T102-snora-0.74-handoff.md` | authorized 2026-12-15; retarget authorized 2026-12-22 |
| T108 | snora 0.74 → 0.77: snora's own fix for a disabled control keeping focus (RFC-157) replaces arama's `unfocus_stale`; T105's tests pass unchanged; the ring-contrast test measures `palette.focus`; every control 0.76 reports as having no room is found, and rows of arama's own wrap; Home, End and the Page keys are checked in the two list dialogs; arama stops wiring Tab, which snora now answers. Handoff: `rfcs/handoffs/T108-snora-0.77-handoff.md` | T102; authorized 2026-12-23; retargeted to 0.76 2026-12-24 and to 0.77 2026-12-27 |
| T106 | arama's five text fields move to snora's text input (0.74): an edge of 3:1, focus drawn as the ring is, the hint in italic. Labels for fields named only by their hint are recorded for T097 and T098. Handoff: `rfcs/handoffs/T106-snora-text-input-handoff.md` | T102; authorized 2026-12-22 |
| T095 | `arama_theme::rhythm`, the `page`/`form`/`section` helpers, the footer by page, the literal-spacing guard (§5.5), the matrix assertions (§5.1–§5.4) and room for the focus ring (§5.6), with today's views listed as known failures. Handoff: `rfcs/handoffs/T095-layout-foundation-handoff.md` | RFC accepted |
| T096 | Settings (§3.1): the tab bar, the form, Language as a select, plain labels | T095 |
| T097 | Explorer and the footer (§3.2, §2): the margin, the toggle's selected look, the gallery grid, thumbnails stored at the measured size (Q2), the path shortened in the middle | T095, T087 |
| T098 | Cache, Setup and the dialogs (§3.3, §3.4); **the whole cache move in one change** (Q5: out of Settings, into Cache, the File system tab removed, the cache's own disk figure); the footprint's loading state (#21); the rail measurement (§3.5); plurals (#11) | T095, T100 |
| T100 | **Not layout; in 0.44.0 (owner, 2026-12-02: "Yes.")**: one cache activity at a time. *Cache delete* and *Prune* are guarded against every kind of indexing, including runs started from Settings, which *Prune* misses today (Q5, #19). Where the buttons are today. Handoff: `rfcs/handoffs/T100-one-cache-activity-at-a-time-handoff.md` | T092 |
| T099 | The 0.45.0 release candidate: §5.7's captures, the store screenshots, and the metainfo URLs pinned to the tag | T096–T098 |

T095's matrix assertions start with each of today's failures recorded by name.
Each later task removes its own entries.

- **The list only shrinks.** A test checks it against a committed count that
  may only go down, so nothing is added to it quietly.
- **It must be empty before `0.45.0` is tagged.** That is a release-gate item,
  not a hope.

From then on, a new failure turns CI red.

**T100 is a safety fix and should not wait for the layout release.** It is
small, touches the button where it is today, and T098 then moves the guarded
button. The owner decides whether it joins 0.44.0.

**T097 runs after T087** (0.44.0). Both touch the gallery: T087 adds the
arrow-key moves, and T097 the grid they move through. The shared geometry
function (§3.2) is written once, in whichever task lands first, and reused.

**Privacy in the captures (T099).** Today's captures show the developer's home
path and user name in the folder field and the footer. Anything published must
not:

- the store screenshots, and any capture attached to a public pull request,
  use a neutral fixture location (for example `/tmp/arama-demo/Pictures`);
- they show no user name, home path or e-mail address;
- the review checks each published image for this before it leaves the
  machine.

## 8. Non-goals

- **No new colours, typography or icons.** This RFC is about placement and
  spacing.
- **No right-to-left layout.** arama ships English and Japanese; the helpers
  take a `LayoutDirection` so it stays possible.
- **No change to what any control does.**

## 9. What the review changed (2026-12-02)

The owner asked for this scope to be reviewed against the two fundamental
principles. Each change, with the principle it answers:

| Change | Was | Now | Principle |
|---|---|---|---|
| Gallery grid (Q2) | leftover shared between the gaps | cells widen by less than one column | users not confused: a few pictures are not scattered, and gaps do not jump |
| Aside toggle (Q3) | moves between the aside's edge and the rail | stays at the toolbar's first place | users not confused (principle 10) |
| Language (Q4) | radio group, applied while arrowing | `select`, applied when chosen | users not confused (principle 11) |
| Reading width (Q1) | fixed 720 px | scales with text size | finally clean: the setting means what it says at every text size |
| Truncation (principle 6) | "…" at the end, full text in a tooltip | paths shortened in the middle; full text reachable by keyboard | users not confused (the file name survives); RFC 054's first principle |
| Choice groups (§3.1) | Text size laid out across, the others stacked | all stacked | one shape for one kind of control |
| Layout helpers (§4) | arama's own | arama's own, shaped for snora and offered to it | finally clean: no second design system |
| Literal guard (§5.5) | numbers in `spacing`/`padding` | also named constants, `space()`, and unexplained fixed sizes | robust: the guard covers what the 81 values actually are |
| Known failures (§7) | removed task by task | may only shrink; empty before the tag | robust: a list that cannot grow quietly |
| Gallery geometry (§3.2, §7) | not mentioned | one function for drawing and arrow keys; T097 after T087 | robust: no two calculations to drift |
| Cache controls (Q5) | *Cache delete* labelled where it is | moved to the Cache page, named for what it deletes | users not confused: one place for one job, and a destructive action that says what it removes |
| Labels (#17) | not covered | plain words, no abbreviations | users not confused |
| Captures (§7) | before and after, for the store | neutral fixture path; no name, home path or e-mail in anything published | safe and secure: the owner's privacy rule |

### Second review (2026-12-02): the five answers checked against the code

| Answer | Found | Change | Principle |
|---|---|---|---|
| Q1 | the label column had no way to be measured | measured in layout (iced `table`'s two-pass), never a number; labels stack above controls when both cannot fit | robust: correct in every language and text size |
| Q2 | thumbnails stored at 224 px, drawn up to ~460 physical px | store them at a measured size (about 512); regenerate through the cache's versioning; growth capped at a third | finally clean: fix the cause, not hide it; the slider keeps its meaning |
| Q3 | the toggle already never moves; #6 was the missing margin | keep it; give its "on" state the selected look, not the primary-action look | users not confused: on is not "press me" |
| Q4 | — | confirmed keyboard-operable through `snora::render`; languages named in themselves; no Apply step | users not confused; RFC 054 kept |
| Q5 | the disk figure is the models' disk; delete has no indexing guard | measure the cache's own disk and say so; same guard as Prune; Confirm names what is kept | safe: no index lost mid-run; users not confused: a number says what it measures |

