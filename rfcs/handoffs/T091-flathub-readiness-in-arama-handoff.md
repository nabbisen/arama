> **Local machine resource rules (2026-11-30, revised the same day to the owner's
> rules file):** the handoffs README's rule supersedes this handoff's test and
> gate lists. Every heavy run goes through `scripts/guarded-run.sh`. Locally:
> fmt, clippy and tests **of the changed crates only**: no full workspace suite
> and no `cargo +1.94` build, since CI runs both on the architect's pull request.
> Work in the one long-lived `.git-exclude/tmp/dev-worktree`. Report each heavy
> pass's duration and peak temperature. **New or changed tests go in their own
> `tests.rs` files**, never an inline `#[test]` module. T086, T090 and T091 run
> one after another.

> **AUTHORIZED 2026-11-30 — owner:** *"Authorized."* Written 2026-11-30 by the
> architect, under [RFC 051](../proposed/051-flatpak-distribution.md) §5 step 2.
> The owner chose Flathub and accepted its generative-AI policy (*"I know it. I
> will proceed."*).
> **The `PKGBUILD`s are removed** (owner: *"Drop AUR support."*): take §6.4's
> *removed* branch. Delete `packaging/linux/PKGBUILD` and
> `packaging/linux/arama-bin/` entirely.
>
> **Flathub's generative-AI policy applies to this task's surroundings, not to
> its files.** This task changes arama's own repository: an app id, a desktop
> file, icons and an AppStream metainfo file. These are arama's code and data,
> and the owner discloses them like the rest. **Nothing here is the Flathub
> manifest, the cargo-sources manifest, the submission PR, or any text sent to
> Flathub, and nothing here may become one.** Those are the owner's own work
> (RFC 051 §0).
>
> Independent of T086, T087 and T090, except §6.3's keyboard line (see there).

# T091 Handoff — Flathub readiness in arama's own repository

## 1. Purpose

Give arama what a Flatpak of it needs from upstream, in a tagged release, so
that the owner can write the Flathub manifest against a real tag:

- one Linux application id, `io.github.nabbisen.arama`, used by the running
  window, the desktop file and the icons;
- an AppStream metainfo file that passes Flathub's validator;
- screenshots at stable, tag-pinned URLs.

## 2. Background

- **Flathub's rules** (read 2026-11-22; RFC 051 §0, §3):
  - the id must match the metainfo's `<id>` exactly;
  - `io.github.` ids need at least four components;
  - metainfo goes in `/app/share/metainfo/<id>.metainfo.xml`;
  - `appstreamcli` warnings count as errors (*"Both errors and warnings are
    considered to be fatal"*);
  - mandatory: `id`, `metadata_license`, `project_license`, `name`, `summary`,
    `developer` (with an `id` attribute in reverse DNS and a `<name>`),
    `description`, `launchable`, `url type="homepage"`,
    `content_rating type="oars-1.1"`, `releases`, `screenshots`;
  - an icon that is SVG, or a square PNG of at least 256 px;
  - screenshot `<image>` URLs must be direct links **from a tag or a commit, not
    a branch**; the window at most 1000×700 (2000×1400 HiDPI), with its shadow
    and rounded corners, and at least one in English;
  - a brand colour (light and dark) is recommended;
  - name under 20 characters; summary ideally 10–25, at most 35.
- **No email or personal contact is required** in the metainfo. None may be
  added: the owner's privacy rule. `developer` is `id="io.github.nabbisen"` with
  `<name>nabbisen</name>`.
- **Today** (2026-11-30):
  - `LINUX_APPLICATION_ID = "arama"` (`app/src/core.rs:179`), guarded by
    `window_title_and_linux_application_id_match_the_desktop_file`
    (`app/src/core/tests.rs:1332`), which requires the id to equal the desktop
    file's basename. That guard carries the rename for free;
  - `packaging/linux/arama.desktop` has `Icon=arama`;
  - icons are `packaging/icons/hicolor/<size>x<size>/arama.png` (32–256) and
    `packaging/icons/arama-300.png`;
  - `README.md:1` links the 128 px icon by its raw `main` URL.
- **User data does not move.** Data locations come from
  `ProjectDirs::from("", "", "arama")` (`env/src/dir.rs:47`), not from the
  application id. Say so in the CHANGELOG, so nobody fears a reset.
- **The T057 screenshots were never committed.** They live in
  `.git-exclude/tmp/t057-store-screenshots/`. They are 1560×1020, the 0.43.0
  look, and have no window shadow.
- Tools present here: `appstreamcli`, `desktop-file-validate`, `flatpak`.

## 3. Applicable RFC and requirements

[RFC 051](../proposed/051-flatpak-distribution.md) §0, §2.3 (the network
statement before install), §3, §5 step 2. RFC 053 §6.2 (the window's id, and its
guard test). `PRIVACY.md` (the text the network statement summarises). The
handoffs README rules.

## 4. Change scope

- `app/src/core.rs` (the constant and its comments), `app/src/core/tests.rs`
  (the guard's path and text)
- `packaging/linux/arama.desktop` → `packaging/linux/io.github.nabbisen.arama.desktop`
- `packaging/icons/hicolor/<size>x<size>/arama.png` →
  `…/io.github.nabbisen.arama.png`, every size
- new: `packaging/linux/io.github.nabbisen.arama.metainfo.xml`
- new: `packaging/linux/screenshots/` (the committed screenshots)
- `README.md` (the icon link)
- `packaging/linux/PKGBUILD`, `packaging/linux/arama-bin/` (removed or updated,
  §6.4)
- `docs/src/users/installation.md` (the Linux section, if it names the desktop
  file or icon)
- `CHANGELOG.md` `[Unreleased]`

## 5. Explicit non-change scope

- **Any Flathub manifest, cargo-sources file, or file meant for the Flathub
  repository.** Not drafted, not sketched, not in an evidence file. If a check
  needs a manifest, stop and say so; the owner provides it.
- `packaging/windows/` (the MSIX identity is separate).
- The data-location identity (`ProjectDirs` stays `"arama"`).
- The window title (`"arama"`).
- The portal question (RFC 051 §2.2). It waits for the owner's Phase 0 build.

## 6. Required implementation

1. **The id, everywhere at once.**
   - `LINUX_APPLICATION_ID = "io.github.nabbisen.arama"`.
   - Rename the desktop file to the same basename, with
     `Icon=io.github.nabbisen.arama`, and keep everything else in it.
   - Rename every hicolor icon to the id.
   - Point the guard test at the new file.
   - Update `README.md`'s icon link to the new path. Pin it to a tag or commit
     only if it would otherwise break before the next release; say which.
   - `desktop-file-validate` passes.
2. **Screenshots.** From the current `origin/main`, through
   `scripts/gui-session.sh`, under a fresh isolated profile with the fixtures:
   - **Content:** at least the explorer with a populated gallery, the similar
     pairs dialog with results, and Settings; English first, then Japanese
     versions of the same.
   - **Size:** window at most 1000×700 logical. This display's scale is 1.2,
     so state the physical size. Include the window's shadow and rounded
     corners if the compositor draws them, and say if it does not.
   - **Files:** commit them under `packaging/linux/screenshots/` as PNG, with
     names that say what they show.

   T086 and T087 change the look. The 0.44.0 release-candidate task re-takes
   these if they do, so keep the capture steps in the package, repeatable.
3. **The metainfo**, `packaging/linux/io.github.nabbisen.arama.metainfo.xml`:
   - the mandatory tags of §2;
   - `metadata_license` `CC0-1.0`, `project_license` `Apache-2.0`;
   - the summary within 35 characters;
   - the homepage and bug-tracker URLs to the GitHub repository;
   - `launchable type="desktop-id"` = the new desktop file;
   - OARS 1.1 with no content flags, since arama shows only the user's own
     files;
   - **in the description, the network statement**: one plain paragraph from
     `PRIVACY.md` saying that first run downloads two models from Hugging Face,
     what is and is not sent, and that analysis afterwards works offline. It
     must not promise more than `PRIVACY.md` does;
   - `<screenshots>` pointing at §6.2's files through
     `https://raw.githubusercontent.com/nabbisen/arama/<tag>/packaging/linux/screenshots/<file>`,
     with `<tag>` written as the **next release's tag**. That URL works only
     once the tag exists; say so in the package. The architect checks it at
     release;
   - `<releases>` with 0.43.0 (date and a short description from its CHANGELOG
     entry). The architect adds each new release at tagging;
   - a light and a dark brand colour, taken from the icon;
   - `<supports>`: `pointing`. **`keyboard` only once T087 has landed.** If
     T087 is not in `origin/main` when you start, leave it out and say so;
   - `<provides><binary>arama</binary></provides>`.

   It must pass `appstreamcli validate --pedantic`, with **no warning**, since
   Flathub treats warnings as fatal. Report the full output.
4. **The `PKGBUILD`s**, per the owner's choice in the banner:
   - **removed:** delete `packaging/linux/PKGBUILD` and `packaging/linux/arama-bin/`,
     and say so in the CHANGELOG ("arama no longer ships AUR package files");
   - **kept:** update every path in them to the new names, so they still
     install what exists.

## 7. Required tests

- The guard test, passing against the new desktop file.
- `desktop-file-validate packaging/linux/io.github.nabbisen.arama.desktop`: clean.
- `appstreamcli validate --pedantic packaging/linux/io.github.nabbisen.arama.metainfo.xml`:
  clean, with no warnings.
- A real launch through `scripts/gui-session.sh`, showing that the window's
  app id is the new one (for example `niri msg windows`, or the compositor's
  equivalent) and that the compositor shows arama's icon if the desktop file is
  installed into the isolated `XDG_DATA_HOME`.
- Gates, all `--locked`, tests isolated.

## 8. Required documentation updates

- `CHANGELOG.md` `[Unreleased]`, under Changed: the Linux application id is now
  `io.github.nabbisen.arama`, the desktop file and icons are renamed, and **your
  settings and cache are untouched**. Plus §6.4's line if the PKGBUILDs go.
- `docs/src/users/installation.md`, where it names the desktop file or icons.

## 9. Acceptance criteria

- One id across the window, the desktop file, the icons and the metainfo, and
  the guard test proves the first two agree.
- The metainfo validates with no warnings; the desktop file validates.
- Screenshots committed, within Flathub's size rule, EN and JA.
- No Flathub manifest or Flathub-bound text anywhere in the commits or the
  package.
- Gates green.

## 10. Prohibited shortcuts

- Drafting any part of a Flathub manifest "to test with". If a check needs one,
  stop and report.
- An email address, a personal name other than `nabbisen`, or a home path
  anywhere in the metainfo or screenshots. Check the screenshots' window
  contents: no paths under the home directory.
- Screenshot URLs on a branch (`main`).
- Changing the data-location identity.
- Merging into `main`. Deliver on a branch rebased onto `origin/main`.
- Running any arama binary except through `cargo test`, `cargo run` or
  `scripts/gui-session.sh`.

## 11. Module boundaries

`app/src/core.rs` (one constant), its test, and `packaging/`, `README.md`,
`docs/`. No crate code beyond that constant.

## 12. Compatibility constraints

Linux only. Windows and macOS are untouched: the constant is `cfg(linux)`. A
user who had pinned the old `arama` desktop entry to a dock will see it
unpinned. That belongs in the CHANGELOG line.

## 13. Security constraints

The privacy rule above: the metainfo and the screenshots are public the moment
the tag is.

## 14. Known risks

- **`--pedantic` warnings that cannot be fixed** (a tag Flathub requires but
  `appstreamcli` dislikes). Report each one, with the rule text, rather than
  working around it.
- **The tag-pinned screenshot URLs fail until the tag exists.** This is
  expected; the architect verifies them after tagging.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| One id everywhere? | unit + real UI | the guard test; the compositor's view of the running window |
| Do the files validate? | machine | `desktop-file-validate` and `appstreamcli validate --pedantic`, full output |
| Are the screenshots right? | visual | the committed PNGs, their pixel sizes, and the capture steps |
| No private data, no Flathub-bound text? | source | a `grep` for `@`, `/home/` and the owner's names over the changed files, shown |
| Anything regressed? | machine | the gates |

### 15.2 Deliverables

Commits on a branch rebased onto `origin/main`, and the rows above.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point` section:
the branch, the commits, the `git show` commands, and full repo-relative paths,
one per line. You cannot push: the architect pushes.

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
