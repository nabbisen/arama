> **AUTHORIZED by the project owner, 2026-12-15** (*"Yes. Authorized."*).
> Written by the architect as the 0.44.0 release candidate
> (`.git-exclude/schedule/README.md`). **Start now**, on `ad895e4`.
>
> **The release commit is `ad895e4`** ("0.44.0 release preparation"). Every
> pass below runs **on that commit**: check out exactly it, in a worktree with
> its own `CARGO_TARGET_DIR`. If a later docs-only commit is made (a correction
> to the CHANGELOG from what you observe), the architect will say that it does
> not change the binary.
>
> **Read the draft notes:** `CHANGELOG.md` → [0.44.0], and the 0.44.0 release
> in `packaging/linux/io.github.nabbisen.arama.metainfo.xml`. Several passes
> below exist to confirm or correct a sentence in them.
>
> **Cutting the release (tag, publish) is not part of this task.** It is the
> owner's and the architect's.

# T103 Handoff — release-candidate evidence for 0.44.0

## 1. Purpose

`docs/src/dev/release.md` requires checks that run only once per release, on
the release commit, with observed output:
- the gates;
- the external-FFmpeg contract;
- a local archive sanity check;
- **a real model download**;
- **an upgrade from the previous release**.

0.44.0 adds three passes of its own, because this release makes claims that
only a real window can confirm:
- **keyboard only, everywhere** (the metainfo now declares
  `<control>keyboard</control>`);
- ***Similar pairs* by keyboard**, carried from T087 (review 202);
- **the Linux application id change leaves the reader's data untouched.**

Produce that evidence, so the owner can authorize the tag on facts.

## 2. Background

- **0.43.0** was tagged 2026-11-18. Its release has `SHA256SUMS` (T075) and the
  Linux asset `arama@Linux-x64-gnu-cpu-0.43.0.tar.gz`.
- **Nothing on disk changes format since 0.43.0.** The cache crate and the
  settings file changed only by tests moving into files (T092) and T088's
  subprocess bounds; there is no schema change. The upgrade and the downgrade
  should both be clean, and §6.5 checks that they are.
- **The Linux application id changed** to `io.github.nabbisen.arama` (T091).
  The CHANGELOG says settings, cache and models are stored under the plain
  name `arama` and are untouched. §6.5 checks this, including the window
  settings (T074).
- **The model download stalled once** in T087's session (review 202, R11):
  `Downloading... (0.0 MB)` for 50 s, while the shell's own `curl` worked.
  T084's download, through the same script, worked on 0.43.0. §6.4 finds out
  which holds today, and why.
- `scripts/gui-session.sh` launches any binary through `GUI_SESSION_BINARY`,
  with the isolation and the preflight refusals. Since T101 it floats the
  nested window and sizes it by id. Fixtures live in `.git-exclude/fixtures/`.

## 3. Applicable RFC and requirements

- `docs/src/dev/release.md`:
  - steps 1, 5 and 6;
  - *External FFmpeg artifact-absence gate*;
  - *Once-per-release expensive passes*;
  - the checklist.
- `docs/src/dev/testing.md` (release smoke).
- [RFC 054](../done/054-keyboard-reach.md), the whole of it.
- RFC 041 (data locations); RFC 021 and T071 (model download); T091 (the
  application id).
- The handoffs README rules:
  - isolation;
  - binaries only through `cargo test`, `cargo run` or `gui-session.sh`;
  - toolchains only through a project-local `RUSTUP_HOME`.

## 4. Change scope

**No commit to the repository**, unless a pass finds a defect. In that case
stop and report it, and fix nothing in this task. Evidence goes into the
package and into `.git-exclude/tmp/t103-*/`.

## 5. Explicit non-change scope

- Everything tracked: version, `CHANGELOG.md`, the metainfo, RFCs, workflows,
  code.
- No tag, no release, no `workflow_dispatch` (the architect runs that).
- **No store screenshots** (they are T099's, for 0.45.0).

## 6. Required implementation

1. **Gates on the release commit** (release.md step 1). All `--locked`, with
   tests under full isolation:
   - `fmt --check`, `check`, `test --workspace`,
     `clippy --all-targets -D warnings`;
   - `audit --deny warnings`, `deny check licenses bans sources`;
   - T066's script.
   - These are the once-per-release full runs. Run them one at a time,
     through `scripts/guarded-run.sh`.
2. **The external-FFmpeg contract:**
   `bash scripts/check-external-ffmpeg-contract.sh`, then again with
   `--archive` for §6.3's archive and with `--binary` for a release build
   (`cargo build --release --locked`).
3. **Local archive sanity** (release.md steps 5–6):
   - build `arama-0.44.0.tar.gz` into `.git-exclude/tmp/t103-archive/`;
   - show that its files sit at the root;
   - show that it excludes `.git/`, `.git-exclude/`, `target/` and
     `docs/book/`.
4. **Real model download** (expensive pass 1). Use a fresh isolated profile
   (`ARAMA_DATA_HOME` plus the four `XDG_*` homes in
   `.git-exclude/tmp/t103-download/`), through `gui-session.sh` with the
   release build, and let it download both models. Record:
   - the elapsed time and the bytes received;
   - that both pinned SHA-256 checks passed;
   - the hosts the redirects reached, if your evidence shows them.
   - **If it stalls as in T087,** find out why before anything else:
     - compare the GUI session's environment with your shell's (proxy
       variables, DNS, `NO_PROXY`);
     - read `arama.log`;
     - try the same URL with `curl` from inside the session's environment.
     - Report the cause. Change nothing in `gui-session.sh` or the app;
       the architect decides the fix.
5. **Upgrade from 0.43.0** (expensive pass 2), in a second isolated profile
   (`.git-exclude/tmp/t103-upgrade/`):
   1. **Download `arama@Linux-x64-gnu-cpu-0.43.0.tar.gz` and `SHA256SUMS`**
      into `.git-exclude/tmp/t103-upgrade/bin/`. **Check the asset against
      `SHA256SUMS` before running it.**
   2. **Run 0.43.0** through `gui-session.sh` on the two-folder fixture
      gallery, so it writes settings and a cache. Change three settings:
      - theme;
      - text size;
      - the window's size (T074).
   3. **Run the 0.44.0 release build on the same profile.** Show:
      - all three settings survived;
      - the gallery appears without indexing from nothing;
      - no error toast appears;
      - the data directories are the same paths as before. List them with
        their names, never their full home path (§13).
   4. **The downgrade, on a copy of that profile:** run 0.43.0 again and
      record exactly what you see. If anything is lost, that sentence goes
      in the release notes.
6. **Keyboard only, everywhere** (RFC 054; the metainfo's `keyboard`
   claim).
   - **The setup.** With the release build and a fresh profile, using **no
     pointer at all**, go through:
     - the setup screen (Skip);
     - Explorer, with a folder chosen through the *Folder* button and the
       file dialog it opens;
     - the gallery, its filter and its context menu (Shift+F10);
     - the media focus dialog and its strip;
     - Cache, including a prune and the Confirm dialog of *Cache delete*;
     - every Settings tab;
     - the footer.
   - **For each page or dialog,** list every control, and whether Tab or F6
     reaches it and Enter, Space or the arrows use it.
   - **Any control the keyboard cannot reach or use is a defect.** Report it
     with its page; the architect decides whether the claim waits for 0.45.0.
   - **The file dialog** is the system's, not arama's. Say whether it took
     the keyboard, and that it is outside arama.
     - It may open outside the nested session (through the desktop
       portal). If so, say so, close it, and choose the folder by typing
       its path into the folder field instead. That field is arama's, and
       is part of the walk.
     - Use a path that shows no user name (§13).
7. ***Similar pairs* by keyboard** (carried from review 202), with the
   models from §6.4 (a copy of that profile, not a new download). Using no
   pointer:
   - index the fixture;
   - open *Similar pairs*;
   - move through the list with the arrows;
   - open a pair with Enter;
   - close it with Escape;
   - close the dialog with its *Close* button.

   Show where focus is after each step, and that it returns to the button
   that opened the dialog. Four captures:
   - the list open;
   - after one arrow;
   - the pair opened;
   - after closing.
8. **Release smoke** (`testing.md`): fill in
   `release-smoke-evidence-template.md` for what this machine can exercise.
   Mark the rest `not run` or `environment-dependent`.

**Captures:** §15.1's worst cases only, plus §6.7's four.

## 7. Required tests

§6 is the test. A pass not run is recorded as not run, with the reason.

## 8. Required documentation updates

None. The release notes are the architect's, from your §6.5.4 and §6.6
observations.

## 9. Acceptance criteria

- Every §6 item is observed and reported with its output, on `ad895e4`.
- The 0.43.0 asset's checksum matched `SHA256SUMS` before it ran.
- Every control in §6.6's inventory is reached and used by the keyboard,
  or reported as a defect.
- **Nothing is written outside `.git-exclude/tmp/`.** Show:
  - the home directory's `arama` folders absent afterwards;
  - `~/.rustup` unchanged.

## 10. Prohibited shortcuts

- Running any arama binary, including 0.43.0, except through
  `gui-session.sh` or `cargo test`. Never by name or glob from `target/`.
- Running the 0.43.0 binary before its checksum is checked.
- Reusing a profile between passes, except as §6.7 says. Seeding the
  upgrade profile with 0.44.0 data.
- Using the pointer in §6.6 or §6.7, even once. If a step cannot be done
  without it, that is the finding.
- Inferring an upgrade or downgrade result from §2 instead of observing it.

## 11. Module boundaries

None changed. Scratch only.

## 12. Compatibility constraints

Linux x64 here. macOS and Windows are covered by CI's native smoke and by the
release workflow itself. Say so rather than claim them.

## 13. Security constraints

- The 0.43.0 binary is a downloaded executable: check its checksum first,
  then run it only isolated.
- The model download goes only to the pinned URLs (HTTPS only, since T071).
- **The captures and logs show no user name, home path or e-mail address:**
  - skip the setup screen before any capture, except the one setup capture
    in §6.6, which must not show the model path;
  - redact the media focus dialog's title, which shows the file's full path
    (review 203);
  - redact cargo's absolute paths in kept logs;
  - view every capture before it is kept.

## 14. Known risks

- **HuggingFace changes without notice.** A download failure is a finding,
  not a flake. Report it.
- **The keyboard walk may find a control T085–T087 missed.** That is what it
  is for. Report it; do not fix it.
- **The upgrade may expose a real defect.** Stop and report it; do not work
  around it.
- **Disk:** two models (about 1 GB) per download profile, plus the release
  and debug builds. Clean up `.git-exclude/tmp/t103-*` after the package is
  written, except the captures.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Does the release commit pass every gate? | machine | the gate outputs |
| Does the archive meet its contract, with no ffmpeg bundled? | machine | the contract script, the archive listing |
| Does a real download work today, and if not, why? | real system | elapsed time, bytes, checksum results, or the cause |
| Does 0.43.0 → 0.44.0 keep settings, window and cache? | real UI | 2 captures (before, after) and the state files |
| What does a downgrading user see? | real UI | 1 capture and the observed behaviour |
| Can every control be reached and used by keyboard? | real UI | §6.6's inventory, one capture per page |
| Does *Similar pairs* work by keyboard, with focus returning? | real UI | §6.7's 4 captures |

### 15.2 Deliverables

The rows above, observed, in one package.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point`
section: the release commit it ran on, and full repo-relative paths, one per
line, to the evidence files. Report observed output; a check not run is
recorded as not run. **Describe a capture only from what you have measured or
read in it.**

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
