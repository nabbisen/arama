# RFC 055: Page layout — one frame, one rhythm, nothing cut or repeated

**Status:** **Proposed.** Written 2026-12-02 by the architect. The owner
authorized writing it and making it the theme of 0.45.0 (*"Yes. Authorized."*),
which is not acceptance of this RFC. Each task in §7 needs its own banner.

**Raised by:** the owner, 2026-12-02: *"As long as I saw, the view layouts were
ugly. Elements were not arranged neatly in the space."*

**Relates to:**
- [RFC 053](../done/053-headless-layout-matrix.md): the layout matrix, which
  this RFC extends with new assertions;
- [RFC 052](../done/052-text-size-and-reach.md): text size;
- [RFC 054](./054-keyboard-reach.md): keyboard reach (Tab order follows the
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
| 6 | Explorer | the folder field and *Similarity pairs* start at one x; the filter, the path line and the gallery at another | the aside toggle sits in the header row and pushes it right |
| 7 | Explorer | the folder path appears twice (in the field, and as a line under the filter) | two views each show it |
| 8 | Explorer | the gallery stops at about 60% of the width, leaving a ragged band | fixed thumbnail columns, aligned to the start |
| 9 | every page | the footer cuts the path mid-word ("…/red-squa") with no ellipsis, flush against *Thumbnail size* | `Wrapping::None` with no ellipsis |
| 10 | Cache, Settings | the footer shows *Thumbnail size* and "0 files (1 dirs scanned)", which mean nothing there | the footer is the same on every page |
| 11 | every page | "1 dirs scanned" | no plural form |
| 12 | Cache | a tall empty gap between the prune row and the filter; "MiB" sits off the baseline of its field | literal paddings, and no row alignment |
| 13 | every page | a toast covers the footer's text | the toast and the footer share the corner, with no inset |
| 14 | side rail | "Explorer" and "Settings" touch the edges of the active item's fill | label width against the item's fill (to measure: arama's or snora's) |
| 15 | every page | the vertical gaps between rows differ from row to row | see the 12 values above |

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
6. **Nothing is cut silently.**
   - A text that cannot fit ends in "…" and is available in full, by a tooltip
     or the place it comes from.
   - A value is never clipped.
7. **Say it once.** One piece of information has one place on a page.
8. **Show only what applies.** A control appears where it has an effect:
   *Thumbnail size* on the Explorer, not on Cache or Settings.
9. **Every number has a name.** A value carries its label and unit, and a count
   has its plural form, in both languages.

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
- **The aside toggle** (Explorer only) belongs to the aside's edge, not to the
  page's toolbar row, so it never moves the margin (#6). §6 Q3 decides where
  exactly.
- **The footer** shows each page's own status (#10):
  - Explorer: the file count, the selected path ending in "…" (#9), and
    *Thumbnail size*;
  - Cache: the cache totals;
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
  Language        (•) English
                  ( ) 日本語
  Theme           (•) Light
                  ( ) Dark
                  ( ) High contrast light
                  ( ) High contrast dark
                  High-contrast maps core colours …   ← a note sits under its control
  Text size       (•) Default  ( ) Large  ( ) Larger
  ↑ label column (longest label + md)      ↑ controls start here
```

- **The tabs** are snora's tab bar (`app_tab_bar`), which marks the open tab.
  arama does not imitate it with styled buttons.
- **The 600 × 400 box is removed.** The tab content is the page body: one
  scroll area, as wide as the window allows, up to the reading width (§6 Q1).
- **File system:** each figure gets a label ("Disk: 1,816.3 GB free of
  3,722.0 GB"). *Cache delete* sits in a section with a sentence saying what it
  deletes.

### 3.2 Explorer (#6–#9)

```text
  [▸]  [ /path/to/folder ……………………………………………… ] [Folder]   [Similarity pairs]
       [ Filter by filename … ]  [×]  12 of 240
       ┌────┐ ┌────┐ ┌────┐ ┌────┐ ┌────┐ ┌────┐ ┌────┐ ┌────┐
       │    │ │    │ │    │ │    │ │    │ │    │ │    │ │    │   ← fills the width (§6 Q2)
       └────┘ └────┘ └────┘ └────┘ └────┘ └────┘ └────┘ └────┘
```

- One toolbar row: the folder field, *Folder*, and *Similarity pairs* (with its
  "available when …" note under it while it is off).
- The filter row starts at the same x.
- The duplicate path line goes; the field already shows the path (#7).
- The gallery fills the width (§6 Q2).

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

- First, measure it: is the label wider than the item, at Default text size?
- If arama passes the width, fix it here.
- If it is snora's item width, the architect writes a letter, as for the ring.

## 4. How it is built

- **`arama_theme::space`:** a small module that reads `tokens().spacing` and
  names the uses (`page_margin()`, `section_gap()`, `row_gap()`,
  `group_gap()`). A view never writes a number.
  - The names say *why*; the tokens say *how much*.
  - A preset with different density then changes everything at once.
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
5. **No literal spacing.** A guard script, beside
   `scripts/check-untranslated-strings.sh`, fails on `.spacing(<number>)` or
   `.padding(<number>)` in `app/src` and `crates/ui/*/src`, outside
   `arama_theme::space`. It runs in CI.
6. **Eyes, once:** every page, in English and Japanese, Light and Dark, at the
   launch size and at the minimum size, before and after.
   - The owner reviews these before 0.45.0. Layout is partly taste, and the
     tests can prove the rules but not the taste.
   - The same captures become the store screenshots (RFC 051) at the 0.45.0
     release candidate.

## 6. Questions for the owner

- **Q1. The reading width for forms (Settings).**
  - Recommended: **720 logical px**: wide enough for the label column, the
    controls and the notes at Larger text; narrow enough that a line of a note
    stays readable. It starts at the margin, not centred.
  - Alternative: no maximum, so forms fill the width.
- **Q2. The gallery's grid.**
  - Recommended: **as many columns as fit, with the leftover width shared
    equally between the gaps**, so the grid reaches both margins at any size.
    The thumbnails keep the size the slider sets.
  - Alternatives: (b) the leftover stays at the end (today, and as most file
    managers do); (c) the thumbnails grow to fill the width.
- **Q3. The aside toggle.**
  - Recommended: **at the top of the aside's own edge**, by the folder tree it
    opens. When the aside is closed, it sits in the rail's column, under the
    rail items.
  - Alternative: keep it in the toolbar row, but as the row's first item at
    the margin, so it no longer pushes the row (#6).

## 7. Tasks (0.45.0; each needs its own banner)

| Task | Content | Depends on |
|---|---|---|
| T095 | `arama_theme::space`, the `page`/`form`/`section` helpers, the footer by page, the literal-spacing guard (§5.5) and the matrix assertions (§5.1–§5.4), with today's views listed as known failures | RFC accepted |
| T096 | Settings (§3.1): the tab bar, the form, File system's labels | T095 |
| T097 | Explorer and the footer (§3.2, §2): the toolbar, the aside toggle, the gallery grid, the path with "…" | T095 |
| T098 | Cache, Setup and the dialogs (§3.3, §3.4); the rail measurement (§3.5); plurals (#11) | T095 |
| T099 | The 0.45.0 release candidate: §5.6's captures, the store screenshots, and the metainfo URLs pinned to the tag | T096–T098 |

T095's matrix assertions start with each of today's failures recorded by name.
Each later task removes its own entries. At the end the list is empty, and from
then on a new failure turns CI red.

## 8. Non-goals

- **No new colours, typography or icons.** This RFC is about placement and
  spacing.
- **No right-to-left layout.** arama ships English and Japanese; the helpers
  take a `LayoutDirection` so it stays possible.
- **No change to what any control does.**
