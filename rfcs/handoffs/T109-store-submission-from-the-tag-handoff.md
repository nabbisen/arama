> **AUTHORIZED by the project owner, 2026-12-26** (*"Yes."*, in answer to
> the architect's proposal to write T109, automatic Microsoft Store
> submission from the release workflow, after T107). Written by the
> architect from RFC 045 (accepted 2026-08-25) and from omriss's account of
> their release pipeline
> (`.git-exclude/upstream/omriss/receive/omriss-to-app-teams-release-pipeline-2026-12-24.md`).
>
> **When to start:** after T107 is accepted and on `main`. Start from
> current `main`. One task at a time.
>
> **No credential reaches you, and nothing is published by you.** You
> cannot push, and the Store's secrets are readable only by jobs on a
> release tag. Every Store step is tested against fakes, and rehearsed on
> `windows-latest` by a dry run the architect starts. The first real run is
> the 0.45.0 tag, which the owner authorizes.

# T109 Handoff — The release tag also submits arama to the Microsoft Store, checked before anything is published

## 1. Purpose

arama is on the Microsoft Store (product `9NFCF9WN6Z7S`). Since RFC 045's
first half, the release workflow builds and checks the Store package
(`package-msix`), and the owner uploads it in Partner Center by hand.

This task is RFC 045's second half. A pushed release tag:
1. checks, **before anything is published**, that the Store will accept
   arama's sign-in, that the app is arama's, and that no draft submission
   is pending;
2. publishes the GitHub Release, as today;
3. then submits the same `.msix` to the Store, sets "What's new" to a
   line naming the version and its release notes, commits the
   submission, and records its id.

Nobody types a token, uploads a file or clicks a button. The owner's one
act is the authorization of the tag, given in words before it is made, as
today.

## 2. Background

- **The owner's decisions, 2026-12-26** (RFC 045 §5 and §12 asked for
  them):
  - **No approval click.** The owner removed the `microsoft-store`
    environment's required reviewer: *"for easiness on release
    automation. It is my decision for now."* The authorization is the
    owner's words before the tag. The architect asks for it for every
    tag and records it in the review and the schedule. That stays.
  - **The five secrets are on the `microsoft-store` environment**, none
    at repository level (names checked by the architect, 2026-12-26):
    `AZURE_AD_TENANT_ID`, `AZURE_AD_APPLICATION_CLIENT_ID`,
    `AZURE_AD_APPLICATION_SECRET`, `SELLER_ID`, `STORE_PRODUCT_ID`.
- **The environment accepts release tags only** (set by the architect,
  authorized 2026-12-26). Its deployment rule is a tag rule,
  `[0-9]*.[0-9]*.[0-9]*`. It was proved by a throwaway branch,
  `0.0.0-env-probe`, as omriss §2.2 describes: the environment refused
  it before any step ran, and a control environment with the same
  pattern accepted it. Everything the probe made was deleted.
  - **What this means for you:** no run on a branch can reach the
    secrets, so no rehearsal can sign in. The first real sign-in is
    0.45.0's tag. `store-check` (§6.3) is what makes that safe: if it
    fails, nothing is published.
- **What already exists** (`.github/workflows/release-executable.yaml`):
  - triggers: a pushed tag `[0-9]+.[0-9]+.[0-9]+`, and
    `workflow_dispatch` (a build-only rehearsal);
  - `build` (5 variants), then `package-msix` (Windows, CPU variant):
    the AppxManifest is `0.0.0.0` in the repository and derived from the
    tag, the package is installed and launched on the runner, and the
    `.msix` is uploaded as an artifact;
  - `source-archive`, then `release` (gated on `github.ref_type ==
    'tag'`): 8 assets, `SHA256SUMS`, notes from the annotated tag;
  - after T107: a `packaging-check` job that the build jobs need.
  - Top-level `permissions: contents: write`. Actions are pinned by
    version tag (`actions/checkout@v6`, …), except `Jimver/cuda-toolkit`,
    which is pinned by commit.
- **omriss's pipeline** (the letter, and its scripts, Apache-2.0, at
  commit `0549785` of `github.com/nabbisen/omriss`):
  - `scripts/install-msstore.sh` and `scripts/msstore-cli.pin`;
  - `scripts/store-check.sh`;
  - `scripts/store-release-notes.sh` and
    `scripts/test-store-release-notes.sh`;
  - `scripts/check-workflows.sh`;
  - `.github/workflows/release.yml`.

  Their 0.19.0 tag (2026-12-26) submitted to the Store through this
  shape, green in every job. Setting "What's new" was rehearsed against
  fakes, and first proved in the Store by their next tag. Read the
  letter whole: its §4.5 and §6 are the traps.

## 3. Applicable RFC and requirements

- RFC 045: Half B (§5, as decided above), §6 (how a submission's fate
  surfaces), §10 (testing), §11 (risks).
- RFC 042 §3b: every release also goes to the Store.
- RFC 034 and RFC 037: nothing is published until everything it depends
  on has succeeded. A failure leaves a tag with no release, which is
  visible and recoverable.
- `docs/src/dev/release.md`: the release procedure.

## 4. Change scope

- `.github/workflows/release-executable.yaml`: two new jobs, the publishing
  condition, permissions, and action pins (§6).
- New scripts under `scripts/`, adapted from omriss's (§6.2 to §6.5),
  each with the file header naming its source and licence.
- Tests for the scripts and for the workflow's structure, under
  `scripts/tests/` (T107's place).
- `docs/src/dev/release.md`: the Store's part of a release, and what to
  do when a Store job fails (§6.7).
- `CHANGELOG.md`.

## 5. Explicit non-change scope

- **No secret value, ever:** not in a file, a log, a test or the
  package.
- **No change to the GitHub environment or its rule, and no repository
  variable.** Those are the owner's and the architect's (§6.7 says
  which).
- **No change to what `build`, `package-msix` and `source-archive`
  build, or to the `.msix`.**
- No crates.io publishing: arama publishes no crate.
- No Flathub file of any kind (T107's banner applies).
- No polling of certification after the commit (§14).

## 6. Required implementation

### 6.1 Only a pushed tag publishes

- **Every job that publishes or reads a Store secret runs only if:**
  `github.event_name == 'push' && github.ref_type == 'tag'`.
  - That covers `release`, `store-check` and `store-publish`.
  - Today `release` checks only `github.ref_type == 'tag'`. A
    `workflow_dispatch` run started on an existing tag would therefore
    publish again; the new condition stops that.
  - A rerun of a tag's run keeps its event, so rerunning a failed job
    still works.
- **`workflow_dispatch` stays a dry run:** no input, no checkbox (omriss
  §0.1).
- **The tagged commit must be on `main`.** Before anything is
  published, check that it is an ancestor of `origin/main`. Unreviewed
  code is refused, whatever tag points at it.

### 6.2 Install the Store CLI, pinned and checked

- Do not use `microsoft/microsoft-store-apppublisher`. RFC 045 §1 named
  it, but even pinned it installs `msstore` at `latest` (omriss §6,
  lesson 4), and that program receives the Store secret.
- Adapt `install-msstore.sh` and its pin. One fixed version, over https,
  with its SHA-256 compared against a hash kept in the repository. On a
  mismatch, delete the download and unpack nothing.
- **Check the hash yourself, three ways, before you record it:**
  - computed from the download;
  - GitHub's `digest` for the release asset;
  - the release's own `.sha256.txt`, which is UTF-16 encoded.

  Report all three.

### 6.3 `store-check`: prove the Store before anything is published

A job on `windows-latest`, `environment: microsoft-store`,
`permissions: contents: read`. It does three things, and nothing else:
1. **All five values are present.** Check each by name, and report every
   one that is missing. An empty value made omriss's first run fail with
   a misleading error (their §4.3).
2. **Sign in:** `msstore reconfigure`. Check its exit code; it exits
   `-1` after about 20 s on refused credentials.
3. **Read the app once:** `msstore apps get`.
   - It must be an object with an `id` equal to `STORE_PRODUCT_ID`.
   - **`PendingApplicationSubmission` must be absent.** Read the key
     regardless of case. `msstore publish` deletes a pending draft
     silently.
   - **Never print the answer:** it is seller data, in a public log.

**`release` needs `store-check`.** Until the repository variable
`STORE_PUBLISH` is `true`:
- `store-check` passes at once, with a notice saying the Store is off.
  It is not skipped, because a skipped job would skip `release` too.
- `store-publish` is skipped.
- The `.msix` stays a release asset that can be uploaded by hand, as
  today.

Secrets reach commands as environment variables, quoted, never as
expression text inside a script.

### 6.4 `store-publish`: submit, set "What's new", commit

The job:
- runs on `windows-latest`, with `environment: microsoft-store` and
  `permissions: contents: read`;
- `needs` every check and `release`: a Store submission never exists
  without its GitHub Release;
- runs if `vars.STORE_PUBLISH == 'true'` and §6.1's condition holds.

Follow omriss §4.5 in its order. It ends in the order Microsoft
documents: create, update, upload, commit.
1. `msstore publish <msix> -id <id> --noCommit`, with `TMP` and `TEMP`
   set to an empty folder under `runner.temp`.
2. `msstore submission get`, and check that this draft is the
   **pending** submission. Record its `Id` and `ApplicationPackages`.
3. In every listing language, set
   `Listings.<lang>.BaseListing.ReleaseNotes` to
   `arama X.Y.Z. Release notes: https://github.com/nabbisen/arama/releases/tag/X.Y.Z`.
   Change nothing else, and write the JSON back as pure ASCII.
4. `get` again, and fail unless:
   - every listing reads the new text;
   - the `Id` is the same;
   - `ApplicationPackages` is unchanged.
5. Upload the CLI's own `Upload.zip` again, the same bytes, to
   `FileUploadUrl`. It is one block blob, with `+` written as `%2B`.
   Require 201.
6. Check that the pending submission is still this one, then commit it
   (`msstore submission publish`).
7. **Read the status yourself, with a time limit,** until the
   submission has left commit processing.
   - Fail on any `…Failed`, on `Canceled`, on an error, or on a status
     you don't know.
   - Do not use `msstore submission poll`: at v0.4.5 it exits 0 for all
     but `CommitFailed`, and has no timeout.
8. **Write the submission id and its last status to the job summary**
   (RFC 045 §6's floor). It is the durable record of what was sent.

Rules from omriss's experience that are not optional:
- **`FileUploadUrl` is a credential** (a SAS that can write to the
  submission).
  - Mask it with `::add-mask::` as soon as it is read.
  - Keep it in a file, never in an argument.
  - Never print the CLI's output: `get` and `update` both carry it.
- **On Windows:**
  - make Python write `\n` (`newline="\n"`). A trailing `\r` stops
    `::add-mask::` from matching, and the address would print unmasked;
  - pass the URL as a file. MSYS rewrites arguments that look like
    paths.
- **Each failure message says which side of the commit it is on.**
  - Before the commit, a rerun is safe: it replaces our own draft.
  - After the commit, look in Partner Center first. A blind rerun would
    delete a submission that is in review.

### 6.5 Tests that keep it honest

- **Scripts against fakes:** a fake `msstore` and a fake upload,
  covering every answer the scripts can meet:
  - sign-in refused; a missing value; an app with another id; a pending
    submission;
  - CRLF output; a banner line before the JSON;
  - a draft that changed under us; an upload that is not 201;
  - each failing status, an unknown status, a time-out.
- **The workflow's structure, parsed:** fail on each of these:
  - a publishing job that can run on `workflow_dispatch`;
  - a publishing job that stops needing one of the checks;
  - `store-publish` not needing `release`;
  - an approval job or a `dry_run` input;
  - `contents: write` on a Store job;
  - an `always()` on a publishing job;
  - an action not pinned to a commit;
  - `store-check` running anything but presence, `reconfigure` and
    `apps get`.
- **Each structure rule is proved by a mutation:** the test breaks a
  copy of the workflow in exactly that way, and the check must fail
  and say what caught it. Report the count, and each one caught.
- **The workflow parses as YAML** (omriss lesson 5). Say what parses it.
- **A Windows rehearsal in every dry run** (omriss lesson 12): on
  `windows-latest`, without secrets:
  - run the install script for real;
  - run `store-release-notes.sh` against the fakes;
  - make one real `curl` call to an address that cannot answer, which
    must fail at the connection and not on an option.

  This is the one Store path a `workflow_dispatch` can prove.

### 6.6 Pin the release workflow's actions

In `release-executable.yaml`, pin every action to a full commit SHA,
with its version in a comment, as `Jimver/cuda-toolkit` already is.
Credentials are in scope in this workflow now. For each pin, report the
tag it came from and how you checked that the tag resolves to that
commit.

### 6.7 The release procedure

In `docs/src/dev/release.md`:
- **Before the first Store release:** the owner or the architect sets
  `STORE_PUBLISH=true`.
- **Before every tag** (read-only):
  - the environments list;
  - `microsoft-store`'s tag rule;
  - its five secret names;
  - the repository variables.

  The commands are omriss §2.3's, with arama's names.
- **After a tag:** the submission id from the job summary. Certification
  happens later, in Partner Center (§14).
- **When a Store job fails:** what to do before the commit and after
  it (§6.4).
- **If arama is ever priced, this stops working** (RFC 045 §1:
  free products only).

### 6.8 CHANGELOG

Under Unreleased, for developers: releases are submitted to the
Microsoft Store from the tag, after checks; the release workflow's
actions are pinned to commits.

## 7. Required tests

- §6.5's tests and mutations pass, and each mutation is caught.
- **A `workflow_dispatch` dry run of the commit, on a branch** (the
  architect starts it; you cannot push):
  - every build job is green;
  - `release`, `store-check` and `store-publish` are skipped by the
    event;
  - §6.5's Windows rehearsal is green.
- The local gates for the files you change. T107's packaging check is
  green.

## 8. Required documentation updates

`docs/src/dev/release.md` (§6.7), `CHANGELOG.md` (§6.8), and the
workflow's own comments.

## 9. Acceptance criteria

- Only a pushed tag can run `release`, `store-check` or
  `store-publish`.
- `release` needs `store-check`; `store-publish` needs every check and
  `release`.
- A tagged commit not on `main` is refused before anything is
  published.
- The Store CLI is one pinned version, checked by SHA-256.
- No secret or SAS can reach a log. The tests show the masking holds
  with CRLF output.
- Every action in the release workflow is pinned to a commit.
- §6.5's mutations are all caught; the dry run is green.

## 10. Prohibited shortcuts

- `microsoft/microsoft-store-apppublisher`, or `msstore` at `latest`.
- `msstore submission poll` as the status check.
- A `dry_run` input, an approval job, or `always()` on a publishing job.
- Any secret at repository level, or any secret in a test.
- Printing `apps get`, `submission get` or `update` output.
- Testing against the real Store, or asking anyone for the credentials.
- A regular expression in place of parsing for the structure rules'
  inputs where a field's value matters.

## 11. Module boundaries

`.github/workflows/release-executable.yaml`, `scripts/` and
`scripts/tests/`, `docs/src/dev/release.md`, `CHANGELOG.md`. No Rust
code. No other workflow.

## 12. Compatibility constraints

- The release keeps its 8 assets, its checksums and its notes. The tag
  pattern is unchanged.
- A tag with `STORE_PUBLISH` unset releases exactly as today, with
  `store-check`'s notice.
- Scripts run in Git Bash on `windows-latest` and in bash on
  `ubuntu-latest`. Python 3 is allowed, standard library only (T107).

## 13. Security constraints

- Store jobs have `permissions: contents: read`; only `release` has
  `contents: write`.
- Secrets reach commands as environment variables, quoted; never as
  `${{ }}` inside a script's text.
- The SAS is masked, kept in a file, and never passed as an argument
  (§6.4).
- Copied scripts keep omriss's Apache-2.0 notice and name their source
  commit.
- Nothing in the package names a person, a home path or an e-mail
  address. The seller and tenant ids are not written anywhere.

## 14. Known risks

- **The first real sign-in is 0.45.0's tag** (§2). If `store-check`
  fails, nothing is published. The tag then waits without a release,
  is fixed in settings, and its run is rerun.
- **"What's new" is the newest step for omriss too:** built and
  rehearsed by them, and not yet proved in their Store when they wrote.
  If their next tag shows a fault, they will tell us. Read their letter
  again before 0.45.0.
- **Certification is not watched.** It takes hours or days, after the
  job ends; a rejection shows only in Partner Center (RFC 045 §6). The
  job records the submission id; watching it later is a decision kept
  for after a few releases.
- **Store APIs and the CLI change.** The pin and the fakes make a change
  visible as a red job, not as a silent wrong submission.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Can only a pushed tag publish, and only after every check? | machine | the structure tests; each mutation caught |
| Do the scripts fail safely on every answer? | unit | the fake-`msstore` tests' output |
| Does the Windows path hold (masking with CRLF, MSYS paths, the install)? | machine | the dry run's Windows rehearsal log, redacted |
| Is the CLI the one we checked? | review | the three hashes |
| Are the actions pinned to what their tags name? | review | the pin table |
| Does the release procedure say it? | review | the `release.md` diff |

### 15.2 Deliverables

The commit, the rows above observed, and the branch for the architect's
dry run.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point`
section: the commit, the `git show` command, and full repo-relative
paths, one per line, to the evidence files.
- Report observed output only; a check not run is recorded as not run.
- `cargo clippy` is not needed (no Rust); every script check runs on the
  final commit.
- You cannot push: report the commit, and the architect pushes and runs
  the dry run.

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
| Module boundaries | §11 |
| Compatibility constraints | §12 |
| Security constraints | §13 |
| Known risks | §14 |
| Required evidence | §15 |
| Review-request format | §16 |
| Authorization banner | Top of file |
