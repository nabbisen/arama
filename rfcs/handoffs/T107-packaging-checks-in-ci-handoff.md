> **AUTHORIZED by the project owner, 2026-12-23** (*"Yes."*, in answer to
> the architect's proposal of packaging checks in arama's CI). Written by the
> architect after logolig shared what they learned publishing on Flathub
> (`.git-exclude/upstream/logolig/receive/logolig-to-app-teams-flathub-publication-and-update-2026-12-23.md`).
>
> **When to start:** after T106 is accepted and on `main`; before T095.
> Start from current `main`. One task at a time.
>
> **Upstream only.** This task changes arama's own repository. It does not
> write, read for editing, or generate anything that goes to Flathub: no
> Flatpak manifest, no `cargo-sources.json`, no Flathub pull request or text,
> no script that edits any of them (RFC 051 §0, Flathub's generative-AI
> policy). If a step seems to need one, stop and ask the architect.

# T107 Handoff — Packaging checks in arama's CI: the MetaInfo and desktop file stay valid, and a release's version, date and screenshots match its tag

## 1. Purpose

Flathub builds arama from a tagged source, and rejects a MetaInfo or a
desktop file that does not validate. Today nothing in arama's CI checks
either, and the release procedure does not mention the MetaInfo's
`<release>` entry. For 0.44.0, the architect caught a stale release date by
hand just before tagging.

This task adds three checks, so a broken file or a stale entry is found on
the commit that causes it, or before a tag publishes anything:

1. **On every push and pull request:** the MetaInfo validates strictly, the
   desktop file validates, the newest `<release>` is the workspace version,
   and every screenshot URL is pinned to that version's tag and names a
   file that exists.
2. **In the release workflow, before anything is built:** on a tag push,
   the newest `<release>` is the tag, and its date is the tag's date; on a
   rehearsal (`workflow_dispatch`), its date is today's.
3. **The desktop file's one hint is fixed:** it names two main categories.

## 2. Background

- **Measured by the architect, 2026-12-23, on `main` at `dfbf16c`:**
  - `appstreamcli validate --strict --no-net packaging/linux/io.github.nabbisen.arama.metainfo.xml`:
    "Validation was successful" (appstreamcli on the architect's machine).
  - `desktop-file-validate packaging/linux/io.github.nabbisen.arama.desktop`:
    passes, with one hint: `Categories=Graphics;Photography;Utility;`
    "contains more than one main category; application might appear more
    than once in the application menu". Graphics and Utility are both main
    categories; Photography belongs under Graphics.
  - The MetaInfo has **no `<screenshots>`**. Flathub requires at least one.
    T099 (the 0.45.0 release candidate) adds them, pinned to the tag (RFC
    055 §7). The screenshot rule of §6.1 is written now and tested with
    fixtures, so it holds from T099's first screenshot.
  - Icons: PNGs at 32, 48, 64, 128 and 256 px under
    `packaging/icons/hicolor/`. Not changed here.
- **What already exists:**
  - The release workflow (`.github/workflows/release-executable.yaml`)
    checks `[workspace.package].version` against the tag, in the `build`
    job (`Verify manifest version matches the tag`, only when
    `github.ref_type == 'tag'`) and again in `source-archive`.
  - A test checks the window's Linux application id against the desktop
    file (`window_title_and_linux_application_id_match_the_desktop_file`,
    `app/src/core/tests.rs`).
  - Repository-text checks are one workflow each, running a script under
    `scripts/` with no Rust toolchain (`.github/workflows/untranslated-strings.yaml`
    runs `scripts/check-untranslated-strings.sh`).
- **What logolig's CI does** (their letter, §1.1): strict MetaInfo and
  desktop validation on every change; the newest `<release>` equal to the
  workspace version; on release, the date near the tag's date, and the
  screenshot at the tag equal to the file. This task does the same for
  arama, in arama's own way.

## 3. Applicable RFC and requirements

- [RFC 051](../proposed/051-flatpak-distribution.md) §3 (what Flathub
  requires) and §6 ("the metainfo validates and the listing shows the
  screenshots").
- [RFC 055](../proposed/055-page-layout.md) §7 (T099: the store screenshots
  and the MetaInfo URLs pinned to the tag).
- `docs/src/dev/release.md` (the release procedure; §6.4 adds the MetaInfo
  step).
- The handoffs README rules: isolation, and tests in `tests.rs` files or a
  `tests/` directory.

## 4. Change scope

- **New:** `scripts/check-packaging.py`, its fixtures, and its tests.
- **New:** `.github/workflows/packaging.yaml`.
- `.github/workflows/release-executable.yaml`: one new job (§6.3).
- `packaging/linux/io.github.nabbisen.arama.desktop`: the `Categories` line.
- `docs/src/dev/release.md`, `CHANGELOG.md`.

## 5. Explicit non-change scope

- **Nothing that goes to Flathub** (the banner): no manifest, no
  `cargo-sources.json`, no Flatpak build, no Flathub text, and no script
  that writes or rewrites any of them.
- **No screenshots added** (T099), and no MetaInfo text changed.
- **No icon change.** A 512 px icon or an SVG is a separate decision.
- **No change to the existing version-against-tag steps** in `build` and
  `source-archive`; §6.3 adds a check beside them.
- **No network** in the checks: validation runs with `--no-net`.

## 6. Required implementation

1. **`scripts/check-packaging.py`** (Python 3, standard library only, like
   `scripts/check-inline-test-modules.py`). Parse XML with
   `xml.etree.ElementTree`, never with regular expressions. Three modes:
   - **`check-packaging.py`** (every push and pull request):
     1. run `appstreamcli validate --strict --no-net` on the MetaInfo and
        `desktop-file-validate` on the desktop file; fail on any error or
        warning from either, and **also on a desktop-file hint** (§6.5
        removes the only one);
     2. the MetaInfo's `<id>`, the `<launchable type="desktop-id">`, and the
        desktop file's name all agree on `io.github.nabbisen.arama`;
     3. the **newest** `<release>` (the first, and the one with the latest
        date; fail if those differ) has `version` equal to
        `[workspace.package].version` in `Cargo.toml`;
     4. **every `<screenshot>`'s `<image>` URL** has the form
        `https://raw.githubusercontent.com/nabbisen/arama/<version>/<path>`,
        where `<version>` is the newest `<release>`'s version, and `<path>`
        is a file in the working tree. (On the release commit, the tag is
        that version and that commit, so the URL resolves once the tag is
        pushed.) With no screenshots, this rule passes and says so.
   - **`check-packaging.py --tag <tag>`** (a tag push): all of the above,
     then:
     - the newest `<release>`'s version equals `<tag>`;
     - its `date` is the tag's date **in the tagger's own time zone**
       (`git for-each-ref refs/tags/<tag> --format='%(taggerdate:short)'`),
       or the day before (a release commit made in the evening and tagged
       after midnight). Anything else fails, with both dates in the
       message.
   - **`check-packaging.py --candidate`** (a rehearsal on a branch): all of
     the first mode, then: the newest `<release>`'s date is within one day
     of today's date in UTC, either way (the owner's time zone is ahead of
     UTC; the window covers it). The message says this is a rehearsal and
     what the tag-time rule will be.
   - Every failure names the file, the rule, what was expected and what was
     found. Exit 0 only when every rule passes; print one line per rule.
2. **`.github/workflows/packaging.yaml`:** on push to `main` and on pull
   requests to `main`, on `ubuntu-latest`: install `appstream` and
   `desktop-file-utils` from the runner's package manager, print both
   tools' versions, run the fixture tests (§7), then
   `python3 scripts/check-packaging.py`. Its own workflow, with a header
   comment in the style of `untranslated-strings.yaml`: what it checks, and
   what it cannot (it does not run Flathub's own linter, which needs a
   Flatpak build).
3. **`release-executable.yaml`: a `packaging-check` job** that runs before
   anything is built:
   - same tool installation as §6.2;
   - on a tag push, `check-packaging.py --tag ${{ github.ref_name }}`; on
     `workflow_dispatch`, `check-packaging.py --candidate`;
   - checkout with enough history for the tag's tagger date
     (`fetch-depth: 0`, or fetch the tag explicitly);
   - **`build`, `source-archive` and `package-msix` each `needs` it,** so a
     failure leaves no build, no draft and no release. Say in the package
     how this changes the order of the jobs.
4. **`docs/src/dev/release.md`:** a step before the tag, beside the version
   bump: add the release to the MetaInfo (`<release version="X.Y.Z"
   date="YYYY-MM-DD">`, the date being the day the tag will be pushed), and
   what the three modes check. Say that the rehearsal checks the date too,
   and that if the tag is pushed on a later day, the date is updated first.
5. **The desktop file:** `Categories=Graphics;Photography;` (Utility
   removed). `desktop-file-validate` then reports nothing. Say in the
   package where arama appears in a menu before and after, on the desktop
   you test on, and give the capture.
6. **`CHANGELOG.md` `[Unreleased]`:** on Linux, arama is listed once in
   the application menu, under Graphics. Plain words, as the existing
   entries are. The CI checks are not user-facing and are not listed.

## 7. Required tests

- **Fixture tests for every rule and every mode.** Under `scripts/tests/`,
  one fixture per case: a MetaInfo, a desktop file and a `Cargo.toml`
  version, small and made for the case. At least:
  - the real files on `main` (passes);
  - a stale newest `<release>` version (fails, rule 3);
  - releases out of date order (fails, rule 3);
  - an id, launchable or desktop-file name that disagrees (fails, rule 2);
  - screenshots: none (passes, says so); pinned to the right tag and
    present (passes); pinned to `main` (fails); pinned to an older tag
    (fails); a path not in the tree (fails);
  - `--tag`: a tag that is not the version (fails); the date equal to the
    tagger's date (passes); the day before (passes); two days before
    (fails); the day after (fails). Build the tag in a throwaway git
    repository under `.git-exclude/tmp/`, with a fixed tagger date and time
    zone (`GIT_COMMITTER_DATE`), never in arama's repository;
  - `--candidate`: today, yesterday and tomorrow in UTC (pass), two days
    either way (fail), with "today" injected for the test, never read
    from the clock inside a test.
- The runner for these tests is a test file the test-layout check accepts.
  Say which, and show it passing.
- **Gates, run locally:** the fixture tests, `python3
  scripts/check-packaging.py` on your commit, the test-layout check, and
  `cargo fmt --all --check` if any Rust file changed (none is expected).
  **The rest is CI's.** No `cargo build` is needed for this task.
- **CI evidence:** the `packaging` workflow green on your pushed branch is
  the architect's to observe after pushing; you cannot push. Run the
  workflow's commands locally in the same order, and give their output.

## 8. Required documentation updates

- `docs/src/dev/release.md` (§6.4).
- `CHANGELOG.md` (§6.6).
- The header comments of `packaging.yaml` and of the new release job.

## 9. Acceptance criteria

- `scripts/check-packaging.py` passes on the commit, in all three modes
  where they apply, and every fixture gives its expected result.
- `desktop-file-validate` reports nothing on the desktop file.
- The `packaging` workflow runs on push and pull request; the release
  workflow's `packaging-check` runs first, and every build job needs it.
- `docs/src/dev/release.md` names the MetaInfo step.
- No file that goes to Flathub was created or changed.

## 10. Prohibited shortcuts

- A regular expression in place of an XML parser.
- Skipping the validators when a tool is missing: a missing tool fails
  the check with its name.
- Treating a warning or a desktop-file hint as a pass.
- A date check that reads the clock inside a test.
- Testing `--tag` against a tag in arama's own repository, or creating a
  tag there.
- Any Flatpak manifest, `cargo-sources.json`, Flatpak build, or Flathub
  text (the banner).
- Changing the MetaInfo's text, or adding a screenshot.

## 11. Module boundaries

- `scripts/` and `scripts/tests/`.
- `.github/workflows/packaging.yaml` and one job in
  `.github/workflows/release-executable.yaml`.
- `packaging/linux/io.github.nabbisen.arama.desktop` (one line).
- `docs/src/dev/release.md`, `CHANGELOG.md`.
- No Rust code.

## 12. Compatibility constraints

- Python 3 as the runner provides it; standard library only.
- The tools come from `ubuntu-latest`'s packages; their versions may be
  older than a developer's. Record both versions in the workflow log, and
  in the package, the versions you ran locally.
- The existing release steps keep their behaviour; the release only gains
  a check that runs first.

## 13. Security constraints

- The checks use no network (`--no-net`) and no token beyond the
  workflow's default read access.
- Fixtures contain no user name, home path or e-mail address; the
  throwaway repository's tagger is a placeholder name and address
  (`Test <test@example.invalid>`).
- Logs kept in the package are redacted of absolute paths.

## 14. Known risks

- **The runner's `appstreamcli` may judge differently from a newer one.**
  If it fails on `main`'s file where a newer one passes, report both
  outputs; do not loosen the check.
- **The date window around time zones** (§6.1) is a choice: if a case
  seems to fall outside it wrongly, report it with dates and zones.
- **A rehearsal on a day other than the tag's** will fail the date rule
  until the date is updated. That is the point; release.md says so.
- **Adding `needs` to the build jobs** delays them by the check's minute;
  the order of the release (RFC 034, RFC 037) is otherwise unchanged.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Does each rule catch what it should, in each mode? | unit | the fixture tests' output |
| Does `main`'s packaging pass? | machine | `check-packaging.py` on the commit |
| Is the desktop hint gone, and where does arama appear in the menu? | machine, real UI | `desktop-file-validate` output; a menu capture before and after |
| Does a failing check stop a release before anything is built? | review | the workflow diff; the job order described |
| Does the release procedure say it? | review | the `release.md` diff |
| Was nothing written that goes to Flathub? | machine | `git show --stat` |

### 15.2 Deliverables

The commit, and the rows above, observed.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point`
section: the commit, the `git show` command, and full repo-relative paths, one
per line, to the evidence files.
- Report observed output only; a check not run is recorded as not run.
- **Describe a capture only from what you have measured in it.**
- You cannot push: report the commit, and the architect pushes and observes
  the `packaging` workflow and a release-workflow rehearsal.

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
