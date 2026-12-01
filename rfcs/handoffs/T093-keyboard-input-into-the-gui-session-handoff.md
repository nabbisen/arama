> **AUTHORIZED 2026-12-01** (owner: *"T093 is accepted."*). Written the same
> day by the architect, from review 196's follow-up (T086's real-window walk was
> blocked twice). Start from `origin/main` (T086 has landed, `ebea35a`). **Runs
> before T092**: one task at a time on the machine.
>
> The local machine resource rules apply (handoffs README). Only one GUI
> session at a time.

# T093 Handoff — keyboard input that reaches the app under test, and T086's walk

## 1. Purpose

`scripts/gui-session.sh` gets one way to send keys and text. It reaches **only**
the arama instance under test, inside the nested compositor, and it is proven
to arrive. With it, T086's real-window walk (§6.8, review 196 R3/R4) is done.

## 2. Background

- **The script has no input helper.** `gui_session_focus_check` says *"call
  before every keystroke helper"*, but no such helper exists. Each task has
  improvised with `xdotool`.
- **Plain `xdotool key` on the Wayland backend does not go to the nested
  session.** It goes to the **outer** desktop's X server and, from there, to
  whichever outer window has focus:
  - T086's first walk got keys through only while the nested window happened to
    have the outer focus. Its blind sequence even pressed *Download*.
  - In the rework, the outer session had 16 windows, and 24 keys changed
    nothing in arama (review 196, package
    `evidence/walk-retry2-input-not-reaching-app/README.md`).
  - Those keys, among them Tab, Enter and Space, **may have gone into another
    window on the owner's desktop.** That is a safety problem, not only a
    testing one.
- **The X11 backend** (`GUI_SESSION_BACKEND=x11`) has no window manager in the
  bridge. So `windowactivate` fails, and keys sent with `--window` were not
  delivered either.
- **`wtype` is installed** (`/usr/bin/wtype`). It sends keys through the Wayland
  virtual-keyboard protocol to the compositor named by `WAYLAND_DISPLAY`. Aimed
  at the nested socket, it cannot reach the outer desktop. Whether the nested
  niri supports that protocol is the first thing to establish.
- **Still open from review 192 and review 196:** where the first Tab goes on
  Setup. In a real session with ffmpeg found, Setup has two stops (Download and
  Skip). The first Tab showed nothing, and the second ringed Download.

## 3. Applicable RFC and requirements

- RFC 054 §6, the keyboard-only acceptance walk: steps 1, 2, 6, 7 and 8. Steps
  3–5 are T087's.
- T086 handoff §6.8; review 196 R3 and R4.
- The handoffs README rules: isolation, nothing in the home directory, and the
  machine resource rules.

## 4. Change scope

- `scripts/gui-session.sh`: new input helpers (§6.1), and the documentation at
  the head of the script.
- `docs/src/dev/testing.md`: how a walk sends input.
- Evidence only, no product code.

## 5. Explicit non-change scope

- No arama code. If the walk finds a product defect, report it; do not fix it
  here.
- The outer desktop: no change to its windows, focus or settings.
- No new global dependency. Use `wtype`, already installed, or something the
  nested niri already provides. If neither works, stop and report (§14).

## 6. Required implementation

1. **`gui_session_key KEY…` and `gui_session_type TEXT`.**
   - Each one calls `gui_session_focus_check` first, then sends **only into the
     nested compositor**: `WAYLAND_DISPLAY` is the nested socket, set for that
     one command.
   - They **refuse** if the nested socket is unset or is the outer one.
   - They **never** run `xdotool` without a target, and never against the outer
     display.
   - Key names: `Tab`, `shift+Tab`, `F6`, `shift+F6`, `Return`, `space`, the
     arrows, `Escape`, in whichever form the tool needs.
   - **Backend:** a helper works on the Wayland backend. On the X11 backend it
     either works, proven by the same check, or refuses with a message saying
     to use the Wayland backend.
2. **The delivery check, `gui_session_input_selftest`.**
   - Proves that input arrives: it types a short marker into a text field (the
     folder field), captures, and checks the capture changed in that field's
     region.
   - It then clears the marker without submitting.
   - Every walk runs it once after `gui_session_start`, and **stops** if it
     fails.
3. **A capture after every key.** `gui_session_key` takes `--capture NAME` and
   captures after sending. A walk compares each capture with the previous one
   before the next key.
4. **T086's walk**, with these helpers, from current `origin/main` (T086 has
   landed):
   - **Setup:** a fresh isolated profile, ffmpeg present, models missing.
     Capture after each of the first three Tabs, and report where each one
     lands. If the first Tab shows nothing, say which stop it reached, using
     the Tab order from the committed inventory test. **Never press
     Download.** Leave Setup by Skip.
   - **Then from ready models**, using the fixture, the RFC 054 §6 steps 1, 2,
     6, 7 and 8:
     - choose the fixture folder with the folder field;
     - Settings: language, theme and text size by arrows; toggle *include
       videos*; move the similarity slider;
     - Cache page: the filter and each action;
     - *Cache delete* → the Confirm dialog opens on **Cancel** → Enter cancels →
       focus is back on *Cache delete*; open it again, Tab to *Delete*, and
       confirm;
     - F6 through every region, the footer included.
   - **R4's evidence:** one filled `primary` control in Light, focused and not
     focused (for example *Similarity pairs* once enabled), cropped and
     enlarged 300%.
   - **R1's evidence:** Setup, the header's Folder button, and the Confirm
     dialog, compared with 0.43.0 captures of the same, if the 0.43.0 release
     binary is used for them. A source build of tag `0.43.0` would be a second
     heavy build; use the published binary instead, under the same isolation.
   - **No network:** the walk never downloads.

## 7. Required tests

- `gui_session_input_selftest`:
  - passes on the Wayland backend;
  - **fails, and stops**, when the nested window does not have focus. Show this
    once by focusing the decoy window (`gui_session_decoy_start`).
- `bash -n scripts/gui-session.sh`, and `shellcheck` if available.
- No cargo runs beyond building the binary once, through
  `scripts/guarded-run.sh`.

## 8. Required documentation updates

- `docs/src/dev/testing.md`: input only through the helpers, never plain
  `xdotool`, and why.
- The script's own header.

## 9. Acceptance criteria

- The helpers send only into the nested compositor, and refuse otherwise.
- The selftest proves delivery, and it fails when focus is elsewhere.
- T086's walk is complete and checked key by key, with the first-Tab answer
  stated.
- The R4 and R1 captures are in the package.

## 10. Prohibited shortcuts

- Plain `xdotool key`, `type` or `click` with no target, or against the outer
  display.
- Sending a key without a capture after it and a look at that capture.
- Pressing *Download*, or any other network action.
- Changing arama code to make a walk pass.
- Running two GUI sessions, or a session alongside a heavy build.

## 11. Module boundaries

`scripts/gui-session.sh` and documentation only.

## 12. Compatibility constraints

Existing callers keep working: the new helpers are additions. No existing
function changes its behaviour, except where it would send input to the outer
display (§10).

## 13. Security constraints

**Input must never reach a window outside the session under test.** It must not
reach the owner's desktop, terminals, or another project's window. This is the
reason for §6.1's refusals and for the selftest.

## 14. Known risks

- **The nested niri may not support the virtual-keyboard protocol.**
  - If `wtype` cannot connect, or its keys do not arrive, check whether niri
    offers its own way in (a `niri msg action` or a configuration option) and
    report what exists.
  - If nothing reaches the nested window, **stop and report** with the
    evidence. The architect then decides; do not fall back to the outer
    display.
- **Key names differ between tools.** Map them in the helper, not in each
  walk.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Does input reach only the nested app? | machine | selftest pass on Wayland; selftest fail with the decoy focused |
| Where does the first Tab go on Setup? | visual | captures after Tabs 1–3, with diffs |
| Does every RFC 054 §6 step (1, 2, 6, 7, 8) work? | visual | one capture per key, named after it, with diffs |
| Is the ring visible on a filled control? | visual | R4's crops, 300% |
| Did the look stay as in 0.43.0? | visual | R1's pairs |
| What did it cost the machine? | machine | the guard's lines for the one build |

### 15.2 Deliverables

- A commit on a branch in `.git-exclude/tmp/dev-worktree`, rebased onto
  `origin/main`.
- The evidence above.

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
