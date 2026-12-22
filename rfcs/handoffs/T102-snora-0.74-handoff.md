> **AUTHORIZED by the project owner, 2026-12-15** (*"Yes on both.
> Authorized."*), **§6.5 included**: arama's text-size setting goes through
> snora's `with_text_scale`.
>
> **Retargeted from snora 0.72 to 0.74, authorized by the project owner,
> 2026-12-22** (*"Authorized. Revise it."*). The task had not started.
> 0.74.0 was released on 2026-12-22. Moving to 0.72 and then again would do
> the same work twice, and T095 must be measured on the snora arama keeps.
> snora's letters:
> - `.git-exclude/upstream/snora/receive/0.72.0/snora-0.72.0-to-app-teams-release-news.md`
> - `.git-exclude/upstream/snora/receive/0.74.0/snora-0.74.0-to-app-teams-release-news.md`
>
> **When to start:** now: the first task of 0.45.0 (0.44.0 was released on
> 2026-12-21). Start from current `main`. One task at a time. **T106 (snora's
> text input) follows this one, then T095.**

# T102 Handoff — snora 0.74: toasts that keep their own time, focus that follows the reader's control, text size that grows the targets too, and disabled controls you can read

## 1. Purpose

Move arama from snora 0.69 to 0.74. Five things change for arama's users or
code:

- **Toasts keep their own time** (0.70, RFC-148). snora's toast stack holds
  a toast while the reader is on it, and sends `on_dismiss` when its time is
  up. arama's own hold-and-sweep wiring (`Holds`, `snora::toast::subscription`,
  `on_toast_attention`, `ToastAttention`) was deprecated in 0.70 and is
  **removed in 0.73**: it has to go for arama to compile.
- **Focus follows the control the reader chose** when rows arrive or leave
  around it (0.70, RFC-149), provided the control has an id that stays the
  same. The gallery grows during indexing, and the Cache list refreshes.
  This task makes sure focus stays where the reader put it.
- **The text-size setting also grows targets, icons and the focus ring**
  (0.71), through snora's `Tokens::with_text_scale`. Today arama scales the
  type alone (§6.5, authorized by the owner).
- **A disabled control can be read** (0.73 for checkboxes, toggles, radio
  groups, selects and sliders, RFC-150; 0.74 for buttons, chips and
  controls, RFC-151). It is no longer faded. It keeps a border and a label
  of at least 4.5:1, and shows a slash that says "unavailable" by shape.
  arama's own readable-disabled style (T077) becomes snora's job, and is
  deleted (§6.10).
- **A control with words keeps room for that slash on both sides, in every
  state** (0.74): 44 px wider at 100 % text, enabled too. A control whose
  content is a mark alone says so with `.mark_alone()` and keeps its size.
  Each of arama's 38 controls is classed, and nothing in arama may move when
  the focus or the current item moves (§6.11).

Also, 0.74 needs a **writing direction** on every `design::control`
(§6.2), and arama takes it from one place.

## 2. Background

- **Measured by the architect, 2026-12-22, from crates.io and the published
  0.74.0 sources** (unpacked under `.git-exclude/tmp/snora-074-src/x/`):
  - **The same six crates move, 0.69.0 → 0.74.0:** `snora`, `snora-core`,
    `snora-design`, `snora-interaction`, `snora-style` and
    `snora-widgets`. Every one declares `rust-version = "1.88"` and
    `iced ^0.14`, so neither the baseline (1.94) nor iced moves.
  - `snora` now names `iced_runtime ^0.14` directly; it is already in the
    lockfile through iced (and is arama's own dev-dependency since T105).
  - `mundy ^0.2` stays optional, behind `system-appearance`, which this
    task does not turn on. `mundy` is already in the lockfile through
    `iced_winit`.
  - **§6.1 confirms all of this with the real lockfile diff.**
- **What moves, filtered to what arama uses** (locations on `main` at
  `4a508a6`):

  | snora change | Where arama meets it |
  |---|---|
  | 0.70 §5: `design::button` variants return `Button`, not `Element` | `snora::design::button::link` in `crates/ui/widgets/src/dialog/settings_dialog/tab/about/view.rs:15`, inside `row![]` (which takes `Into<Element>`, so it may compile as it is). arama uses no chip |
  | 0.70 §6–§7, **0.73 §1 (removed)**: `Holds`, `snora::toast::subscription`, `on_toast_attention`, `ToastAttention`, `Toast::with_created_at`, `Toast::is_expired` | `holds` (`app/src/core.rs:259`, `:657`); `Message::ToastSweep` and `Message::ToastAttention` (`app/src/core/message.rs:151`, `:156`; the `use snora::ToastAttention` at `:13`); their arms (`app/src/core/update.rs:60-61`) and handlers (`app/src/core/update/ui.rs:111`, `:125`); `snora::toast::subscription` (`app/src/core/subscription.rs:45`); `.on_toast_attention(..)` (`app/src/core/view.rs:281`). arama names neither `with_created_at` nor `is_expired` |
  | 0.70 §6: `on_dismiss` is also sent when the time is up | `Toast::new(.., Message::ToastDismiss(id))` (`app/src/core.rs:814`, `:869`); `handle_toast_dismiss` only removes the toast (`app/src/core/update/ui.rs:106`), so nothing needs separating |
  | 0.70 §8: a test that expires toasts through `Holds::sweep` fails | `toast_attention_hold_survives_a_sweep_and_expires_once_released` (`app/src/core/tests.rs:1250`) |
  | 0.70 §1–§4: focus follows a control whose id stays the same; a debug build warns, once per control, about a focused control with no stable id when the controls before it changed | the gallery (`Gallery::CURRENT_ITEM_ID`, `crates/ui/main/src/core/views/gallery.rs:40`), growing during indexing; the Cache page's list; the *Similarity pairs* list |
  | 0.71 §2: a focused slider at its end, or a radio group with nowhere to go, keeps its arrow keys | the similarity slider (`app/src/core/tests/similarity_slider_left_arrow.rs`); arama's collection routing on the arrows (`app/src/core/update/keyboard.rs`) |
  | 0.71 §3: sheets grow with the text; a tab bar that does not fit wraps | arama uses neither: confirm |
  | 0.71 §4: a key press with Ctrl carries no `text` | `keyboard.rs` reads `key` and `modifiers`: confirm it reads no `text` |
  | 0.71 §5, **0.73 §4**: `Tokens::with_text_scale` scales the six text roles, every target floor, icons, the toast's × and the ring's width. **A size or padding set by hand does not follow it** | arama's `TextScale` (`env/src/config/settings.rs`) scales typography alone, in `arama_theme::tokens()` (`crates/theme/src/lib.rs:105-124`). arama sets icon sizes and paddings by hand in its views (for example `icon_trash_2().size(14)`, `icon_arrow_up().size(12)`) (§6.5) |
  | 0.71 §6: `header_menu` set to an empty element covers the page | arama sets no `header_menu`: confirm |
  | 0.71 §8, 0.72 §4, **0.73 §6, 0.74 §5**: `snora-interaction`: `Control::on_key` removed, `Control::on_focus_change` and `ToastReport` deprecated, `MarkGlyph` `#[non_exhaustive]`, `Keyed` removed | arama depends on `snora-interaction` directly (`app/Cargo.toml:85`, in lockstep with `snora`). A `grep` on `4a508a6` finds none of these names in arama: confirm |
  | **0.73 §2**: a disabled checkbox, toggle, radio group, select or slider is drawn legibly with a slash; the pointer over it is `NotAllowed` | arama's two checkboxes, three radio groups and two sliders (`crates/ui/widgets/src/dialog/settings_dialog/tab/general_settings/view.rs`, `crates/ui/layout/src/footer/thumbnail_size_slider/view.rs`) and the media-focus select (`crates/ui/widgets/src/dialog/media_focus_dialog/view.rs:59`) always have a handler: confirm none is ever disabled |
  | **0.74 §1**: `snora::design::control` takes a `LayoutDirection` as its required last argument | **38 call sites** outside tests (§6.2). arama also writes `LayoutDirection::Ltr` by hand in `app/src/core/view.rs:132`, `crates/ui/widgets/src/dialog/media_focus_dialog/view.rs:64` and four places in `general_settings/view.rs` |
  | **0.74 §2**: a disabled button or control has no fill, a border edge, a `text_muted` label at full strength and a slash. snora's own `style::button::{primary, secondary, danger, ghost}` draw this for `Disabled` (`snora-style-0.74.0/src/button.rs:79`) | arama's `primary_readable_when_disabled` (`crates/theme/src/lib.rs`, T077) draws its own disabled look; `arama_theme::{primary, ghost, secondary, danger}` call snora's style, so they get the new look (§6.10) |
  | **0.74 §2**: a control keeps room for the slash on both sides of its content in every state, unless `.mark_alone()` | every `design::control` in arama (§6.11's table) |
  | **0.74 §3**: snora's own text input | **not here: T106** |
  | **0.74 §4**: one word wider than its room is cut on a `snora::control`, a tab label, a breadcrumb, a menu item and the header's title | arama puts paths in some of these (§6.9) |
  | 0.72 §1: `snora::list`; §2: `system-appearance`; §3: a bad number no longer panics | not adopted here (§5) |

- **snora's guides, one per step:**
  - <https://nabbisen.github.io/snora/guides/migration-0.69-to-0.70.html>
  - <https://nabbisen.github.io/snora/guides/migration-0.70-to-0.71.html>
  - <https://nabbisen.github.io/snora/guides/migration-0.71-to-0.72.html>
  - <https://nabbisen.github.io/snora/guides/migration-0.72-to-0.73.html>
  - <https://nabbisen.github.io/snora/guides/migration-0.73-to-0.74.html>
  - <https://nabbisen.github.io/snora/design/text-and-target-size.html>
    (for §6.5)
- **The stale-focus fault is not fixed in 0.74.** snora confirmed it
  (`Control::operate` reports a control only while it has a handler) and
  plans the fix for 0.75 (their reply,
  `.git-exclude/upstream/snora/receive/0.72.0/snora-0.72.0-to-arama-stale-focus-2026-12-19.md`).
  **T105's workaround stays:** `unfocus_stale` and `focus_if_unclaimed` in
  `crates/ui/main/src/core/focus.rs`, and their callers.

## 3. Applicable RFC and requirements

- [RFC 054](../done/054-keyboard-reach.md) §3.3 (focus stays where the
  reader left it).
- [RFC 052](../done/052-text-size-and-reach.md) §2 (text size; restart to
  apply, §2.4) and §4 ("a control whose state is the message should be readable when it is off").
- [RFC 055](../proposed/055-page-layout.md) §1, principle 6 (nothing is cut silently),
  and §7 (snora upgrades move captures once, before the layout work).
- WCAG 2.2:
  - 1.4.1 (not by colour alone: the slash);
  - 1.4.3 and 1.4.11 (contrast of a disabled label and edge);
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
- Every file with a `design::control` call (§6.2, §6.11), and the places
  that write `LayoutDirection::Ltr` by hand.
- `crates/ui/widgets/src/dialog/settings_dialog/tab/about/view.rs`, only if
  §6.2 needs `.into()`.
- A control's id, made once from its row's key, where §6.4 finds a warning
  on a control arama builds.
- `crates/theme/src/lib.rs` (§6.5, §6.10, and `direction()`, §6.2), and
  `env/src/config/settings.rs` if `factor` becomes unused (§6.5).
- Hand-set icon sizes and control paddings in the views (§6.5).
- Tests under the existing `tests.rs` and `tests/` files; `CHANGELOG.md`.

## 5. Explicit non-change scope

- **No text-input change.** arama's five `iced::widget::text_input`s stay
  as they are; T106 moves them to snora's.
- **No `snora::list`, no `system-appearance`, no theme that follows the
  system.** Each is a candidate for its own RFC; the architect writes them.
- **No change to whether a control is disabled.** snora suggests keeping a
  button enabled and saying what is missing when it is pressed ("Say what
  is missing"). Where that would suit arama (for example *Similarity
  pairs* before the models are there) is a design question for its own
  RFC. Record candidates in the package; change none.
- **No runtime text-size switching** (RFC 052 §2.4 stands: a new size
  applies at the next start).
- **No change to `targets.min`** (44 px is WCAG 2.5.5, AAA; a separate
  decision).
- **No new text-size steps.** arama keeps its three, mapped onto snora's.
- **No layout changes** beyond what 0.74's room forces. If a capture or
  the matrix shows a layout defect, report it with figures (§6.11); the
  architect decides whether it is this task's or T095's.
- **No override of snora's toast timing, slash, ring or targets,** and no
  style that brings back a faded disabled look.
- **Do not remove T105's stale-focus workaround** (§2).

## 6. Required implementation

1. **The upgrade.**
   - In `[workspace.dependencies]`, set both `snora` and `snora-interaction`
     to `"0.74"`, then `cargo update -p snora -p snora-interaction`.
   - **Report the lockfile diff.** Expected: the six crates of §2, each
     0.69.0 → 0.74.0, one copy of each, and nothing else. **If anything
     else moves, stop and report it.**
   - **If snora 0.75.0 is released before you start, do not retarget.**
     Tell the architect, who re-measures and amends this handoff.
2. **Build, and one writing direction.** `cargo check --workspace
   --all-targets --locked`.
   - **Add `arama_theme::direction() -> snora::LayoutDirection`**, next to
     `tokens()`, returning `Ltr`, with a doc comment that says why: arama's
     languages (English, Japanese) are both written left to right, and a
     right-to-left language changes this one function.
   - **Pass `arama_theme::direction()` as the last argument of every
     `design::control`** (38 call sites outside tests), and use it in place
     of every `LayoutDirection::Ltr` written by hand (§2's table), the
     `AppLayout` included, so the layout and its controls can never
     disagree.
   - **The other expected compile change** is §2's `button::link`. Add
     `.into()` only if the compiler asks.
   - Fix every deprecation warning by removing what is deprecated (§6.3,
     §6.7), never with `#[allow(deprecated)]`.
3. **Toasts: delete arama's own time-keeping.**
   - **Remove:**
     - the `holds` field;
     - `Message::ToastSweep` and `Message::ToastAttention`, their arms,
       their handlers and the `use snora::ToastAttention`;
     - `snora::toast::subscription(..)`;
     - `.on_toast_attention(..)`;
     - every doc comment that explains them.
   - **Keep `Message::ToastDismiss` and `handle_toast_dismiss`.** Confirm,
     from snora 0.74's source, that the stack sends `on_dismiss` when a
     transient toast's time is up. Say which of arama's toasts are
     persistent, and why (0.69 §1: every error is persistent by default).
     Confirm from source.
   - **Replace `toast_attention_hold_survives_a_sweep_and_expires_once_released`**
     with tests on arama's own `update`:
     - `ToastDismiss(id)` removes exactly that toast;
     - an unknown id removes nothing.
     - snora's testing guide (`docs/src/guides/testing.md` in snora, 0.74)
       says how to test an expiry. If it shows a way to drive the stack's
       time headlessly, add a test that a transient toast's `on_dismiss`
       arrives after its time, and not while the toast holds focus.
     - If it shows no way, say so, and §6.3's real-window check is the
       evidence.
   - **In a real window** (`scripts/gui-session.sh`, keyboard only, the
     triggers T101 used on the Cache page):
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
   - **Move through *Similarity pairs*** if the models are present. If they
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
5. **The text-size setting through snora (authorized by the owner,
   2026-12-15).** In `arama_theme::tokens()`, replace
   `scale_typography(..)` with `tokens_for_preset(..).with_text_scale(step)`:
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
   - **Sizes set by hand (0.73 §4).** List every icon size and every
     control padding arama sets by hand in its views (`.size(..)` on an
     icon, `.padding(..)` on a control). For each:
     - **an icon inside a control, or a control's padding:** multiply it by
       `tokens.text_scale().factor()`, so the control's target grows with its
       text (WCAG 2.5.8). Do it in one helper in `arama_theme`, not at each
       site;
     - **a `.padding(0)` on a wrapper (§6.11)** stays 0;
     - **spacing between controls, and the grid's geometry**, stay as they
       are (snora's spacing does not follow the scale either; the grid is
       T097's).
     - Give the list in the package, each line with its decision.
   - **Tests:**
     - Extend `crates/theme/src/tests/ring_contrast.rs`'s band assertion
       to every preset at every step (`ring_offset >= ring_width + 2`).
     - Add a test that each step's body size is what it was before (16,
       20, 24): the type must not change.
     - Add a test that the hand-set-size helper returns its input at
       Default and 1.5 times it at Larger.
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
6. **0.71's and 0.73's behaviour changes, checked.**
   - `similarity_slider_left_arrow.rs` passes unchanged.
   - **Add a test:** the slider at its minimum, Left arrow, publishes no
     message and moves no collection. Do the same for the radio group at
     its first option.
   - **Confirm by `grep`, and quote the result:**
     - `keyboard.rs` reads no `text` from a key event;
     - arama sets no `header_menu`;
     - no sheet or snora tab bar;
     - no checkbox, radio group, slider or select is ever built without its
       handler (0.73 §2).
7. **`snora-interaction` in arama's tests.** Confirm that nothing names
   `Control::on_key`, `Control::on_focus_change`, `ToastReport`,
   `MarkGlyph` or `Keyed`. If something does, follow the guide that
   removes it.
   - 0.70 §4 may change where focus lands in a test that pinned it after
     rows arrived. **If a focus test's expectation changes, report the
     test, what it asserted, and why, before changing it.** This includes
     every T105 test: they must pass unchanged.
8. **The headless checks.** Run the layout matrix and the Tab-stop
   inventory on `main` and on your commit. **List every result that
   changed, and why.** No blanket re-baseline. Expected to change: the
   matrix's Large and Larger rows (§6.5), and widths of controls with words
   at every size (§6.11). Anything else needs its own reason.
9. **The books' corrections.** Go through the "Re-check" rows of the five
   guides, as T101 §6.10 did, each answered from arama's source:
   - 0.70's "Who is affected" table;
   - 0.71 §6;
   - 0.72's table;
   - 0.73's table and §5 (the text-input correction: T106 answers it);
   - 0.74's table and §4.

   Two are answered by the architect already; confirm them:
   - **"no IPC":** no arama document quotes it. arama does read the
     desktop's colour scheme over D-Bus at start, through iced's default
     `linux-theme-detection` (`mundy` and `zbus` are in the lockfile
     through `iced_winit`).
   - **"never clipped":** list every place where arama puts a path, a file
     name or another long identifier into a `snora::control`, a tab label,
     a breadcrumb, a menu item or the header's title. For each, one capture
     with a path longer than the room. **Fix none here:** RFC 055 §1, principle 6
     (shorten a path in the middle) is T095–T098's.
10. **Disabled controls: snora's look, not arama's.**
    - **Delete `arama_theme::primary_readable_when_disabled`.** Its callers
      use `arama_theme::primary`, which now draws snora's legible disabled
      look. Its doc comment's contrast figures go with it.
    - **Measure, from captures at 100 %, on the Light and the Dark preset:**
      the label of a disabled *Prune*, *Similarity pairs*, and *Sub dir
      depth* arrow, against the page: at least 4.5:1 (1.4.3); the slash
      and the edge: at least 3:1 (1.4.11). Give the pixels you read and the
      ratios. **If one fails, stop and report it**: it would be snora's to
      fix, and the architect writes to them.
    - **Every capture of a disabled control shows the slash.** Name which.
11. **Room for the slash: every control classed, and nothing moves.**
    Class each of the 38 `design::control`s as below, apply the class, and
    give the table in the package with each site's width before and after
    at 100 %.

    | Class | Rule | Sites on `4a508a6` |
    |---|---|---|
    | **A mark alone** (an icon, or the ✕ glyph) | `.mark_alone()` | the folder-tree toggle (`app/src/core/view.rs:152`); the Cache page's refresh, stop and clear (`crates/ui/main/src/core/views/cache_page/view.rs:166`, `:259`, `:270`); the media focus dialog's ←, →, open-with-default and explore (`crates/ui/widgets/src/dialog/media_focus_dialog/view.rs:88`, `:101`, `:113`, `:117`); *Sub dir depth*'s ↓ and ↑ (`crates/ui/widgets/src/dialog/settings_dialog/tab/general_settings/view.rs:93`, `:108`); the gallery filter's ✕ (`crates/ui/main/src/core/views/gallery/view.rs:41`) |
    | **A wrapper that must keep its content's size** (never disabled) | `.mark_alone()`, and a test that it always has its handler | the current gallery cell (`crates/ui/main/src/core/views/gallery/view.rs:184`); the current strip item (`crates/ui/widgets/src/dialog/media_focus_dialog/view.rs:186`); the current pair row (`crates/ui/widgets/src/dialog/similar_pairs_dialog/view.rs:158`); the folder tree (`crates/ui/layout/src/aside/view.rs:37`) |
    | **Words** (with or without an icon) | snora's default: room on both sides | the other 23 |

    - **Why the wrappers:** each wraps only the *current* item. With room,
      the current cell, strip item or pair row would be 44 px wider than
      its neighbours, and the grid or list would jump each time the
      current item moves. `.mark_alone()` keeps the content's size; since
      none of them is ever disabled, no slash is ever drawn across them.
      This is the architect's ruling on a case snora's guide does not name;
      if snora answers otherwise, it changes in a later task.
    - **Headless tests, one per wrapper:** the current item's bounds equal
      a non-current neighbour's bounds, to the pixel, at 100 % and at
      Larger.
    - **For the words class:** run the layout matrix at 1280 × 720 and at
      760 × 520, and report every row that no longer fits (the Cache page's
      prune row, the header, the Settings tabs in the 600 × 400 dialog,
      Setup's two buttons, the ffmpeg rows). Give the figures. **Do not
      shorten a label, shrink a padding, or add `.mark_alone()` to a
      control with words to make it fit.**
    - **Captures at 1280 × 720, 100 %:** the Cache page's top two rows, the
      header, Settings → AI and Settings → General, each with one control
      disabled where the page has one.
12. **`CHANGELOG.md` `[Unreleased]`:**
    - snora 0.74;
    - a toast still waits while you are on it, now kept by snora;
    - focus stays on the item you chose while the gallery fills during
      indexing;
    - larger text sizes also make buttons, icons and the focus ring larger;
    - a button you cannot use now shows a slash and keeps a readable
      label, instead of being faded; buttons with words are a little wider.

    Plain words, as the existing entries are.

## 7. Required tests

- §6.3's toast tests; §6.4's gallery focus test; §6.5's ring, body-size and
  helper tests; §6.6's slider and radio tests; §6.11's four wrapper-size
  tests and their handler tests.
- **Every T105 focus test passes unchanged**, including the no-redraw
  stale-focus test.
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

- `CHANGELOG.md` (§6.12).
- The doc comments of everything §6.3 and §6.10 remove, removed with it.
- `crates/theme/src/lib.rs`: `tokens()` (§6.5) and `direction()` (§6.2).
- Nothing in `docs/src/users/`, unless the text-size page there says the
  setting changes text only, or a page says a disabled button is faded. If
  one does, correct that sentence.

## 9. Acceptance criteria

- **Dependencies:** exactly the six snora crates moved, each once in
  `Cargo.lock`; the baseline and iced are unchanged.
- **Deprecations and removals:** no deprecated or removed snora API is
  named anywhere, and no `#[allow(deprecated)]` is added.
- **Direction:** one `arama_theme::direction()`; no `LayoutDirection::Ltr`
  written anywhere else outside tests.
- **Toasts:**
  - arama keeps no toast time of its own;
  - a transient toast leaves after its time, and stays while focus is on
    its ×;
  - an error toast stays.
  - All three are observed in a real window, with the times.
- **Focus:** focus stays on the reader's gallery item while thumbnails
  arrive before it, headless and in a real window. Every snora warning on
  arama's own controls is answered with an id from the row's key, or
  reported. Every T105 test passes unchanged.
- **Text size:** each step's type is unchanged; targets, icons (snora's
  and arama's hand-set ones) and the ring grow; the ring keeps its band at
  every step. Every matrix change has its reason.
- **Disabled controls:** arama has no disabled style of its own; every
  disabled control shows the slash; the measured label, edge and slash
  meet 4.5:1 and 3:1, or the failure is reported.
- **Room:** all 38 controls classed; the four wrappers keep their
  content's size to the pixel; every layout row that no longer fits is
  reported with figures, not hidden.
- **0.71's and 0.73's changes:** each is confirmed or tested (§6.6, §6.7).
- **Gates:** every gate green.

## 10. Prohibited shortcuts

- `#[allow(deprecated)]`, or keeping deprecated wiring "for now".
- Keeping `Holds` or `ToastSweep` behind `#[allow(dead_code)]`.
- An id made from a row's position, or made in `view` (`Id::unique()`).
- Changing a focus test's expectation without §6.7's report.
- Weakening a layout-matrix rule, or a blanket re-baseline.
- A bare `cargo update`, or turning on `system-appearance`.
- `LayoutDirection::Ltr` written at a call site.
- `.mark_alone()` on a control with words, a shorter label or a smaller
  padding, to make a row fit.
- A style that fades a disabled control, or that hides the slash.
- Removing `unfocus_stale` or `focus_if_unclaimed`.
- Running any arama binary except through `cargo test`, `cargo run` or
  `scripts/gui-session.sh`; never by name or glob from `target/`.
- Inferring §6.3–§6.5's, §6.10's or §6.11's behaviour from the guides
  instead of observing it.

## 11. Module boundaries

- `app/src/core` (toasts, tests, the folder-tree toggle, the layout's
  direction).
- `crates/theme` (§6.2, §6.5, §6.10).
- `crates/ui/main`, `crates/ui/widgets` and `crates/ui/layout`: the
  direction argument, the class of each control (§6.11), hand-set sizes
  (§6.5), ids (§6.4) and the `.into()` (§6.2).
- `env` only for `TextScale::factor` (§6.5).
- No change to the engine or the cache.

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
- §6.9's long-path captures use a fixture path under `.git-exclude/tmp/`,
  redacted before it is kept.
- Redact cargo's absolute paths in kept logs.
- View every capture before it is kept.

## 14. Known risks

- **Controls with words are 44 px wider.** Rows near full will not fit at
  760 × 520, and maybe not at Larger. Report each case; do not weaken a
  rule or squeeze a control (§6.11).
- **A wrapper that grows would move the grid** each time the current item
  moves; §6.11's tests guard this.
- **Larger targets at Larger text may not fit** the 760 × 520 minimum in
  places (§6.5). Report each case; do not weaken a rule.
- **The ring is 3 px wide at 150 %,** so its reach grows. T101's R7 inset
  reads `ring_offset`, so it follows; confirm it in the edge capture.
- **Debug-build warnings may be many** while indexing. List each control
  once, not each line.
- **Screenshots of disabled controls change everywhere,** including the
  evidence T103 and T105 kept; that is expected, and old captures are not
  re-taken.
- **snora 0.75 may be released during the task.** Finish on 0.74 (§6.1).

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Did exactly the measured set move? | machine | the lockfile diff vs §2 |
| Is the deprecated and removed wiring gone? | machine | the diff; `grep` for each removed name, empty |
| Is there one writing direction? | machine | `grep` for `LayoutDirection::Ltr` outside tests: only `direction()` |
| Do toasts expire, wait, and stay? | unit, real UI | §6.3's tests; three real-window observations, with times |
| Does focus stay on the reader's item while rows arrive? | headless, real UI | §6.4's test; before/after captures; the warning list |
| Does the text size grow targets but not change the type? | unit, headless, real UI | §6.5's tests and hand-set-size list; matrix rows; four captures at Larger |
| Can a disabled control be read? | real UI | §6.10's measured ratios, two presets |
| Is every control classed, and does nothing move? | headless, real UI | §6.11's table, its four tests, matrix rows, captures |
| Are 0.71's and 0.73's changes harmless to arama? | unit, review | §6.6's tests and `grep`s |
| What else moved? | headless | §6.8 before/after, with reasons |
| Do the books' corrections apply? | review | §6.9, row by row, with the long-path captures |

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
