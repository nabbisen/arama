> **AUTHORIZED by the project owner, 2026-12-07** (*"Authorized."*), for snora
> 0.68, under [RFC 055](../proposed/055-page-layout.md) §3.5 and §7 (owner,
> 2026-12-07: *"Accepted."*).
>
> **Retargeted to snora 0.69 by the architect, 2026-12-07,** the day 0.69.0 was
> released. 0.69 fixes the one defect T087 could not fix in arama: after Enter
> on the Settings rail item, focus was dropped (review 202, R8). **Proposed to
> the owner: move this task into 0.44.0, before its release candidate,**
> because 0.44.0's subject is the keyboard, and on snora 0.65 the focus ring
> cannot be seen on most of arama's buttons. **Awaiting the owner's decision;**
> the banner will say when to start.
>
> One task at a time. **T095 starts after this one**, so that the side bar's
> captures move once, here, and not again during the layout work.

# T101 Handoff — snora 0.69: a focus ring you can see on every control, focus kept on the rail, and room around the rail's names

## 1. Purpose

Move arama from snora 0.65 to 0.69. This fixes four things arama reported to
snora, and gives arama a fifth for free:

- **The focus ring on a filled control** (our letter of 2026-12-02). Today, on
  the Light and High-contrast-light presets, a focused `primary` button looks
  like the same button, 2 px larger: the ring and the fill measure 1.00:1. Most
  of arama's buttons are `primary`.
- **The active rail item's focus ring** (our letter of 2026-11-19): white on a
  light page, 1.08:1.
- **The rail's names pressed against their highlight** (our letter of
  2026-11-16; RFC 055 #14).
- **Focus dropped after Enter on the Settings rail item** (review 202, R8):
  snora restored focus after a press only when the page's count of focus
  targets was unchanged. 0.69 keeps focus on a side bar item or a tab
  *"whatever the page gained or lost"* (0.68 → 0.69 guide, §6).
- **Toasts say their kind by shape as well as colour** (WCAG 1.4.1).

The task is to prove each in a real window, make arama's own tests assert the
new guarantees instead of reporting the old defects, and remove anything arama
did to work around 0.65 that 0.69 makes unnecessary.

## 2. Background

- **Measured by the architect, 2026-12-07,** in a scratch worktree (removed
  since), on T087's tree (`fcf5b95`): `snora = { version = "0.69", … }` in
  `Cargo.toml:42` and `snora-interaction = "0.69"` in `app/Cargo.toml`, then
  `cargo update -p snora -p snora-interaction`. **Exactly six packages moved,**
  each 0.65.0 → 0.69.0: `snora`, `snora-core`, `snora-design`,
  `snora-interaction`, `snora-style`, `snora-widgets`. Nothing else, and one
  copy of `snora-interaction`. snora 0.69 declares `iced = "0.14"`, and its
  MSRV is still below our 1.94, so neither the baseline nor iced moves.
  `pin-project-lite` is already at 0.2.19 in our lockfile.
- **Not built by the architect** (the local build budget). The one compile-time
  break in 0.66–0.69 is that `snora::Icon` is now `#[non_exhaustive]` (0.67 §1).
  arama only *constructs* `Icon::Lucide(…)` (`app/src/core/view.rs:95`, `:101`,
  `:107`) and `match`es on no snora enum (checked with `grep`). **Expect no
  compile errors.** If there are any, §6.2 says what to do.
- **What moves, from snora's guides, filtered to what arama uses:**

  | snora change | Where arama meets it |
  |---|---|
  | 0.68 §1: the ring sits 2 px off every control; `ring_offset` is 4 (5 in the high-contrast presets), was 2 | every focusable control; `crates/theme/src/tests/ring_contrast.rs` |
  | 0.68 §1: the active rail item's ring is chosen against the rail | `app_side_bar_with(…, SideBarLabels::Beneath)`, `app/src/core/view.rs:115` |
  | 0.68 §4: a rail name keeps an inset from its highlight (6 px on the design path); a rail with a longer name is wider | the same side bar; *エクスプローラー* is the long name |
  | 0.66 §1: with the Lucide font loaded, snora's own marks become "×", "✓", "▾"; a select narrows by up to 8 px | arama loads `LUCIDE_FONT_BYTES` (`app/src/core/settings.rs:20`); the two checkboxes in Settings → General; the select in the media focus dialog; the toasts' close mark |
  | 0.67 §2: every toast carries a mark for its kind; a toast is 360 px wide (was 340) | every toast (`App::push_toast`, `app/src/core.rs`) |
  | 0.68 §2: a dropdown with no room below opens above | the media focus dialog's select |
  | 0.68 §3: a select's chevron keeps its width; a long label wraps | the same select |
  | 0.66 §2: `keeps_focus(id)`; 0.66 §4: focus no longer lands on a control nobody pressed | anything T087 does to keep focus after a press (§6.8) |
  | 0.66 §3, 0.68 §5: radio group in a row; radio and icon-rail targets grow above `targets.min` 24/48 | nothing at arama's default tokens: confirm, do not adopt the row (RFC 055 §3.1 stacks every choice group) |
  | 0.69 §6: a side bar item or a tab keeps focus after it switches the view | the rail (review 202, R8); T087's `rail_focus_restoration_depends_on_the_whole_layers_total_focus_count_matching` (§6.8) |
  | 0.69 §3: focus moved without the pointer is scrolled into view | T087's `scroll_current_into_view` in `crates/ui/main/src/core/views/gallery/update.rs` (§6.8) |
  | 0.69 §6: the tick, the chevron and the × are drawn from snora's own font; the × and the chevron are about 3 px wider | the same controls as 0.66 §1 (§6.6) |
  | 0.69 §1: a toast stack that does not fit shows the newest that fit whole | arama's toasts at the 760 × 520 minimum (§6.7) |
  | 0.69 §2: a stack just built reports a release for every toast | `App::handle_toast_attention` passes it to `Holds::attend`, which ignores it in 0.69: nothing to change |
  | 0.69 §5: the high-contrast presets draw no shadow under a raised card or tooltip | tooltips (the aside toggle's), the dialogs' cards: re-check in captures |
  | 0.66, 0.67 §6, 0.68 §8, 0.69 §7: corrected sentences in snora's book | §6.10 |

- snora's guides, one per step:
  - <https://nabbisen.github.io/snora/guides/migration-0.65-to-0.66.html>
  - <https://nabbisen.github.io/snora/guides/migration-0.66-to-0.67.html>
  - <https://nabbisen.github.io/snora/guides/migration-0.67-to-0.68.html>
  - <https://nabbisen.github.io/snora/guides/migration-0.68-to-0.69.html>
- snora's letters of 2026-12-03 and 2026-12-07 are at
  `.git-exclude/upstream/snora/receive/0.68.0/snora-0.68.0-to-arama-side-bar-2026-12-03.md`
  and
  `.git-exclude/upstream/snora/receive/0.69.0/snora-0.69.0-to-app-teams-release-news-2026-12-07.md`;
  our three letters are in `.git-exclude/upstream/snora/send/`.

## 3. Applicable RFC and requirements

[RFC 055](../proposed/055-page-layout.md) §3.5 (the rail, #14) and §7.
[RFC 054](../proposed/054-keyboard-reach.md) §3.1 (a visible focus on every
control) and §3.3 (focus stays where the user left it). WCAG 2.2: 1.4.1 (use of
colour), 1.4.11 (non-text contrast, 3:1), 2.4.7 (focus visible). The handoffs
README rules: isolation; binaries only through `cargo test`, `cargo run` or
`scripts/gui-session.sh`; probes only in a scratch worktree with its own
`CARGO_TARGET_DIR`; toolchains only through a project-local `RUSTUP_HOME`; tests
in their own files (T092).

## 4. Change scope

- `Cargo.toml` (the `snora` line), `app/Cargo.toml` (the `snora-interaction`
  dev-dependency, §6.1), `Cargo.lock`
- `crates/theme/src/tests/ring_contrast.rs`
- `app/src/core/view.rs` and `app/src/core/update/` only where §6.8 removes a
  focus workaround
- `crates/ui/widgets/src/` only where §6.8 adds `keeps_focus(id)` to a control
  arama builds
- new test files under the existing `tests/` directories, if §6.8 needs them
- `docs/src/dev/testing.md`, only if it describes the ring tests (the architect
  found no such text on 2026-12-07; its contrast section names the side bar's
  active fill, which this task does not change)
- `CHANGELOG.md`, under `[Unreleased]`

## 5. Explicit non-change scope

- **No layout work.** Spacing, margins, the Settings tab bar, the gallery grid:
  T095–T098. If a capture shows a layout defect that 0.69 did not cause, record
  it for T095; do not fix it here.
- **No override of snora's ring, rail or toast.** Not the ring's colour, width
  or offset; not the rail's inset; not the toast's width.
  `AppLayout::toast_marks(false)` is **not** called (§6.7 says why).
- **No adoption of 0.66's horizontal radio group.** RFC 055 §3.1 stacks every
  choice group, and Language becomes a select in T096.
- No direct dependency on `snora-core`, `snora-design` or `snora-interaction`.
  0.68 §7's `MinTarget`, `YieldingRow` and `target_floor` are not for
  applications.
- Any dependency other than the six snora crates.

## 6. Required implementation

1. **The upgrade.** `snora = { version = "0.69", … }`, then
   `cargo update -p snora`. **List every package that moves** and compare it
   with §2. **Stop and report if anything differs.** Never a bare
   `cargo update`.
   - **The `snora-interaction` dev-dependency moves with it** (added by T093
     part 3, review 198, note 1, after the architect's measurement in §2). It
     is `snora-interaction = "0.65"` in `app/Cargo.toml`, which does not
     accept 0.69. Move it into `[workspace.dependencies]` beside `snora`, at
     the same version, with a comment that the two move together, and use
     `{ workspace = true }` in `app/Cargo.toml`.
   - **`Cargo.lock` then holds exactly one `snora-interaction`, at 0.69.0**
     (`cargo tree -d -e normal,dev` shows no snora crate twice). Two copies
     would make the focus tests drive 0.65's logic over 0.69's widgets.

2. **Build.** `cargo check --workspace --all-targets --locked`. §2 expects no
   errors. If one appears, fix it at that site only (for an `Icon` match, a
   `_` arm that does something meaningful, not `unreachable!()`), and report
   the error and the fix.
3. **The ring tests say what is now true.** In
   `crates/theme/src/tests/ring_contrast.rs`:
   - **Keep** the hard assertion that the ring clears 3:1 against the page, on
     every preset.
   - **Add a hard assertion of the band,** on every preset:
     `tokens().focus.ring_offset >= tokens().focus.ring_width + 2.0`. This is
     the property 0.68 relies on to give the ring one neighbour (snora's
     `FocusTokens::ring_offset` doc). Its failure message says that a ring
     without the band touches the control's fill.
   - **Extend the page assertion to every surface arama puts a focusable
     control on:** the page, and the dialog card (Settings, media focus,
     Confirm). Read the card's colour from the same place snora's dialog reads
     it, and name that place in a comment.
   - **Delete** `focus_ring_contrast_against_each_control_styles_own_fill_reported`.
     With the band, the ring never touches the fill, so ring-versus-fill no
     longer measures anything a user sees. Record its last output on 0.65 in
     the evidence (§15), so the before is kept.
   - Rewrite the module's doc comment: what is asserted and why; that 0.68
     fixed the 1.00:1 case arama reported on 2026-12-02. No "reported only".
4. **The ring, seen in a real window.** Through `scripts/gui-session.sh`,
   keyboard only (`xdotool key`), fresh isolated profile, the small fixture:
   - **A focused `primary` button** (for example Settings → AI → *Select…*),
     on **Light** and **High-contrast light**: one capture each, and one row
     of pixels read across the button's edge, as in our letter of 2026-11-19
     (the fill, the band, the ring, the surface, each with its colour). Give the
     ring's ratio against the band.
   - **The active rail item, focused,** on Light: the same capture and pixel
     row. Our letter measured 1.08:1; give the new figure.
   - Captures are at physical pixels (this display's scale is 1.2). Say the
     scale when you give a width in pixels.
5. **The rail's names (#14).** Captures of the side bar in English and
   Japanese, at the default and the largest text size, on 0.65 (`origin/main`)
   and on your commit: eight captures. For each, the rail's width, and the
   smallest gap between a name's ink and its highlight's edge. snora's promise
   is 6 px on the design path (logical); say whether every case meets it.
6. **snora's own marks** (0.66 §1, 0.69 §6). From 0.69 the tick, the chevron
   and the × are drawn from a font snora loads itself. Before and after
   captures of: a checked and an unchecked checkbox (Settings → General), the
   select in the media focus dialog (closed), and a toast's close mark.
   Confirm each mark draws (no box, no "1", no "3"), and give the select's
   width before and after.
7. **Toast marks stay on** (0.67 §2). arama shows no other non-colour cue for a
   toast's kind; the title's wording is the only one. snora's mark is the
   shape cue WCAG 1.4.1 asks for, so arama keeps it. Capture one error, one
   warning and one success toast. Run the layout matrix's `toast_over_gallery`
   case and confirm it passes at the 760 × 520 minimum with the toast now
   360 px wide. At that size, show three toasts at once: 0.69 §1 shows the
   newest that fit whole, and none is squeezed.
8. **Remove what 0.69 makes unnecessary, and assert what it now keeps.** T087
   (review 202) left three things that depend on snora 0.65's behaviour:
   - **The Settings tab buttons.** `SettingsDialog::update`'s `TabSelect`
     returns `operation::focus(tab.button_id())` to keep focus on the tab the
     user pressed. Give each tab button `.keeps_focus(id)` (0.66 §2) with its
     existing id, which names the tab, not its position, and **delete the
     restore.** T087's real-window result (review 202, R11: Enter on *AI*, then
     Tab reaches *File system*) must still hold.
   - **The rail.** T087's
     `rail_focus_restoration_depends_on_the_whole_layers_total_focus_count_matching`
     and `focus_after_the_rail_navigates_to_settings_then_one_tab` assert
     today's snora 0.65 behaviour: focus kept for Cache, dropped for Settings.
     On 0.69 both pages keep it (0.69 §6). **Change these two tests to assert
     that focus stays on the rail item for every page, and that one Tab after
     Enter on Settings reaches the first Settings tab button.** Say in the
     commit that the expectation changed because snora fixed the behaviour, and
     cite the guide. Rename them for what they now check.
   - **`scroll_current_into_view`** in
     `crates/ui/main/src/core/views/gallery/update.rs` scrolls the gallery's
     current item into view after an arrow. 0.69 scrolls any focus moved
     without the pointer into view (0.69 §3: *"Delete any scrolling of your own
     that did this"*). **Delete it,** and keep a test that the current item is
     inside the viewport after ↓ past the last visible row.
   - **Every other T087 focus test passes unchanged.** If one does not, report
     the test, what it asserted and why that was wrong on 0.65, and only then
     correct it.
9. **The headless checks.** Run the layout matrix and the Tab-stop inventory
   (`app/src/core/tests/layout_matrix.rs`, `tab_stop_inventory.rs`) on
   `origin/main` and on your commit. **List every result that changed, and
   why.** Expected: the side bar's width (§6.5), the select's width (§6.6),
   the toast's width (§6.7). Anything else needs its own reason. No blanket
   re-baseline.
10. **The book's corrections.** Go through the "Re-check" tables in the three
    guides (0.66 last section, 0.67 §6, 0.68 §8, 0.69 §7). For each row, say whether it
    applies to arama, with the evidence (a `grep`, a file and line, or a
    capture). Two to look at closely:
    - *"A clickable card is an `iced::widget::button`"*: is any gallery item
      or card in arama still an iced `button` the keyboard cannot reach?
    - *"`paste` is absent from the Linux graph"*: does any reasoning in
      `deny.toml` or `audit.toml` rely on it?
    Report findings. Fix only what is in §4's scope; the rest goes to the
    architect.
11. **`CHANGELOG.md` `[Unreleased]`:** snora 0.69; focus stays on a side-bar item after it opens its page; the focus ring can now be
    seen on every button and on the active side-bar item; the side bar's names
    have room around them; a toast shows its kind by a mark as well as by
    colour. Name only what this task changes.

## 7. Required tests

- §6.3's ring assertions (Tier 1), and §6.8's focus tests if any change.
- Gates, all `--locked`: `fmt --check`, `check`, `clippy --all-targets -D warnings`,
  `test --workspace` (with `ARAMA_DATA_HOME` and the four `XDG_*` homes in
  `.git-exclude/tmp/`), `audit --deny warnings`, `deny check`, T066's script,
  the untranslated strings check, the test-layout check (T092).
- `cargo +1.94 check --workspace --locked`, with
  `RUSTUP_HOME="$PWD/.git-exclude/tmp/rustup-1.94"` (check
  `rustup toolchain list` under it first).
- The layout matrix and the Tab-stop inventory, before and after (§6.9).
- The local resource rules apply: one heavy run at a time, through
  `scripts/guarded-run.sh`, at half the cores, `nice 19` and `ionice -c3`.
  Report each heavy run's duration and peak temperature.

## 8. Required documentation updates

`CHANGELOG.md` (§6.11). The doc comment of
`crates/theme/src/tests/ring_contrast.rs` (§6.3). `docs/src/dev/testing.md`
only as §4 says. Nothing in `docs/src/users/`.

## 9. Acceptance criteria

- Exactly the six snora crates moved, each once in `Cargo.lock` (the
  dev-dependency included); the baseline and iced are unchanged.
- The ring tests assert the band and 3:1 against every surface a focusable
  control sits on; nothing about the ring is "reported only".
- In a real window, the ring on a focused `primary` button and on the focused
  active rail item clears 3:1 against what is next to it, on Light and
  High-contrast light, by pixel reads.
- Every rail capture meets snora's inset, or the shortfall is reported.
- snora's marks draw correctly; toasts carry their mark; the toast case passes
  at 760 × 520.
- Every focus workaround that 0.69 makes unnecessary is gone; T087's focus
  tests pass unchanged, or each change is explained.
- **In a real window, Enter on each rail item, then Tab, reaches that page's
  first control,** for Explorer, Cache and Settings. One capture per page.
- Every changed headless result has its own reason; every row of the book's
  corrections is answered.
- All gates green, including the 1.94 check.

## 10. Prohibited shortcuts

- Overriding snora's ring, rail inset, toast width or marks (§5).
- Keeping the ring-versus-fill test "for information", or weakening the page
  assertion to fit a surface that fails it. A surface that fails is a finding.
- Keeping a focus restore or a scroll that 0.69 makes unnecessary, or an unused one behind
  `#[allow(dead_code)]`.
- Changing a test's expectation without §6.8's report.
- A blanket re-baseline of the matrix.
- A bare `cargo update`.
- Running any arama binary except through `cargo test`, `cargo run` or
  `scripts/gui-session.sh`; never by name or glob from `target/`.
- Inferring §6.4–§6.7 from the guides instead of observing them.

## 11. Module boundaries

`crates/theme` (tests only); `app/src/core` and `crates/ui/widgets` only for
§6.8. No change to `crates/ui/layout`, the engine, or the cache.

## 12. Compatibility constraints

Rust 1.94; iced 0.14 unchanged. Linux is observed here; macOS and Windows build
and run their native smoke in CI (the architect watches them after pushing).
Japanese text falls back to the system's Noto Sans CJK, as snora measured with;
name the face the captures used.

## 13. Security constraints

None new. The usual isolation for every run: nothing written outside
`.git-exclude/tmp/`. **The captures show no user name, home path or e-mail
address** (RFC 055 §7): open the fixture from a neutral location under
`.git-exclude/tmp/`, and check each capture before it goes into the package.

## 14. Known risks

- **The dialog card may fail 3:1 against the ring** where the page passes
  (§6.3). Report it with the figures; the architect decides whether it is
  snora's.
- **A long Japanese name near the rail's 240 px cap now wraps** (0.68 §4).
  arama's names are far from the cap at the default size; check the largest
  text size.
- **The select may open above** in the media focus dialog if it sits low in a
  small window (0.68 §2). That is snora's intended behaviour; record it.
- **T087 lands first.** Read review 202 before §6.8; the three things §6.8
  removes or changes are described there (R8, R9, round 2's "For T101").

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Did exactly the measured set move? | machine | the lockfile diff vs §2 |
| Do the tests assert the new guarantees? | unit | §6.3's tests; the deleted test's last output on 0.65 |
| Can the ring be seen on a filled control and the active rail item? | real UI | §6.4: 3 captures, 3 pixel rows, ratios |
| Do the rail's names have room? | real UI | §6.5: 8 captures, widths and gaps |
| Do snora's marks draw? | real UI | §6.6: before/after captures, the select's width |
| Do toasts carry their mark, and fit? | real UI, headless | §6.7: 3 captures; the matrix case |
| Is every focus workaround gone, focus kept? | unit, headless | §6.8: the diff, `find_focused` results, T087's tests |
| What else moved? | headless | §6.9 before/after, with reasons |
| Does the book's correction apply? | review | §6.10, row by row |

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
