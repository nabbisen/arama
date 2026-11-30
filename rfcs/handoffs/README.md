# Developer Handoffs

**The architect's work orders to the dev team live here.** A handoff converts a
decision — an accepted RFC, or maintenance an accepted policy calls for — into
implementation-ready work, specific enough that the implementer does not have to
invent product or architecture decisions.

There are two kinds, told apart by their names:

- **`NNN-…-handoff.md` — an RFC companion**, keyed by RFC number. It distils one
  RFC for whoever implements, reviews or regression-checks it, and its status is
  inherited from that RFC.
- **`T0NN-…-handoff.md` — a task.** One independently reviewable unit of work.
  It may implement part of an RFC, or carry out maintenance an accepted RFC
  governs (advisory work under RFC 049 §6, for instance). The `T` prefix keeps
  task numbers from colliding with RFC numbers — the two series are independent.

**Every task handoff opens with an authorization banner**, recording the owner's
grant in their own words. Accepting an RFC does not authorize a task, and a task
without a grant in its banner is not to be started.

**Every task handoff covers the 17 items** the architect's operating
instructions require — purpose, background, applicable RFC, change and
non-change scope, required implementation, tests, documentation updates,
acceptance criteria, prohibited shortcuts, module boundaries, compatibility and
security constraints, known risks, required evidence, and the review-request
format — and closes with a checklist mapping each item to its section.

**Required evidence is an evidence plan** (from 2026-11-11): a table of the
questions the work must answer, the cheapest level each is checked at — logic
and state, headless UI, or the real UI — and the captures that remain. A capture
is the worst case, plus one baseline when something is compared. The plan is
stated before work starts; a question found later is added to it, with the
reason, before any capture it implies.

**Nothing is created in the home directory** (from 2026-11-14, owner's rule)
unless it is truly necessary — by the dev team or the architect, in evidence
runs, tests and scratch work alike. Every run of arama sets `ARAMA_DATA_HOME`
into a scratch folder under `.git-exclude/tmp/` — `app-json-settings` then
stores settings under that root (`ConfigManager::with_root_dir`), and tests use
the same seam with a temporary root — together with the four `XDG_*` homes the
toolkit uses. `App::new()` writes its data locations and default settings before
any window exists, so no run of the binary is harmless without this. Scratch
files, fixtures and evidence stay inside the project. A write into the home
directory that cannot be avoided is named in the package, with the reason.
**An arama binary is started only through `cargo test` / `cargo run` with
the task's isolation, or `scripts/gui-session.sh`** (from 2026-11-16, after a
second stray write). Never run a file under `target/` by name or glob:
`target/debug/deps/arama-*` matches builds of the application itself, which
write default settings before any window exists.
**A Rust toolchain that is not installed yet** goes into a project-local
`RUSTUP_HOME` under `.git-exclude/tmp/` (from 2026-11-17): check
`rustup toolchain list` for the exact name first. `cargo +1.90.0` installs a
new 1.3 GB toolchain into the home directory when only `1.90` exists.

**The local machine's CPU and heat are a budget** (from 2026-11-30, owner's
rule, after work on this machine held the CPU and its temperature near their
limits). It binds the dev team and the architect alike:

1. **One heavy job at a time** on this machine: a build, a test suite, clippy, a
   release build, a real-model run or a GUI session. No task worktrees building
   in parallel, and no task started while another one's build or tests run.
2. **Every local `cargo` run is capped and low-priority:**
   `nice -n 19 env CARGO_BUILD_JOBS=8 cargo …`, and test runs add
   `-- --test-threads=8`. The machine has 32 cores; this leaves three quarters
   of them free.
3. **Reuse one build cache.** Worktrees without a plant share one
   `CARGO_TARGET_DIR`, `.git-exclude/tmp/target-shared`, which stays between
   tasks. Do not create and delete a fresh 9 GB target per task. A plant still
   gets its own target, which is deleted after use (the 2026-11-16 rule above).
4. **Run only what the step needs:** `cargo check` and `cargo test -p <crate>`
   while working, and the full workspace suite once, before the package.
5. **Leave to CI what CI runs.** CI runs fmt, clippy, audit, docs, the
   untranslated-strings check, and the minimum Rust version's `cargo check` and
   **full `cargo test --workspace`** on every pull request (`msrv.yaml`).
   **No local `cargo +<baseline>` build** any more: a handoff that still asks
   for one is superseded by this rule. The architect publishes code through a
   pull request (dispatching the native smoke on its branch when the change can
   reach it), so CI is the gate before code reaches `main`. Documentation-only
   commits still go to `main` directly.
6. **No stress loops**, no test run "under load", and no repetition beyond what
   a handoff names. Real model downloads, real inference, release builds and
   GUI sessions only where a handoff requires them.

**References to `.git-exclude/…`** point at files in the working copy that are
not part of the repository: the local rules, the architect's schedule, and the
review records. They are written out so the dev team can find them; a public
reader will not.

RFC 000 (the RFC lifecycle policy) is a meta-policy, not implementable work, so
it has no handoff.

## Index

### RFC companions

| RFC | Handoff | RFC status / shipped |
|----|---------|----------------------|
| 001 | [Migrate UI to snora](./001-migrate-ui-to-snora-handoff.md) | 0.22.0 |
| 002 | [Replace cache engine with localcache](./002-replace-cache-engine-with-localcache-handoff.md) | 0.23.0 |
| 003 | [Side-nav shell redesign](./003-side-nav-shell-handoff.md) | 0.24.0 |
| 004 | [Cache control page](./004-cache-control-page-handoff.md) | 0.25.0 |
| 005 | [Configurable threshold + ffmpeg re-download](./005-threshold-and-ffmpeg-redownload-handoff.md) | 0.26.0 |
| 006 | [i18n foundation](./006-i18n-foundation-handoff.md) | 0.27.0 |
| 007 | [i18n Phase 2 sweep](./007-i18n-phase2-handoff.md) | 0.28.0 |
| 008 | [Gallery filter, AI cleanup, error handling](./008-gallery-filter-cleanup-handoff.md) | 0.29.0 |
| 009 | [Replace custom DirTree with iced-swdir-tree](./009-iced-swdir-tree-handoff.md) | 0.30.0 |
| 010 | [Adopt the Snora Design system](./010-snora-design-system-handoff.md) | 0.32.0 |
| 011 | [Application theme setting](./011-theme-setting-handoff.md) | 0.33.0 |
| 012 | [Workspace housekeeping](./012-workspace-housekeeping-handoff.md) | 0.35.0 |
| 013 | [ELOC splits](./013-eloc-splits-handoff.md) | 0.36.0 |
| 014 | [Explorer aside tree toggle](./014-aside-tree-toggle-handoff.md) | 0.36.1 |
| 032 | [Cross-platform external FFmpeg](./032-cross-platform-external-ffmpeg-handoff.md) | 0.37.0 |
| 033 | [Cache dependency and Rust baseline](./033-cache-dependency-and-rust-baseline-handoff.md) | 0.37.0 |
| 034 | [Release workflow reliability](./034-release-workflow-reliability-handoff.md) | 0.38.0 |
| 035 | [Similarity-dialog cache-error routing](./035-similarity-dialog-error-routing-handoff.md) | 0.38.0 |
| 036 | [Similarity-dialog absence states](./036-similarity-dialog-absence-states-handoff.md) | 0.39.0 |
| 037 | [Release publication atomicity](./037-release-publication-atomicity-handoff.md) | 0.39.0 |
| 038 | [Native smoke on CI runners](./038-native-smoke-on-ci-runners-handoff.md) | 0.39.1 |
| 039 | [Windows `PATH` search reachability](./039-windows-path-search-reachability-handoff.md) | 0.39.1 |
| 040 | [snora 0.29 upgrade and dialog surface](./040-snora-0.29-upgrade-and-dialog-surface-handoff.md) | 0.39.1 |
| 041 | [Application data locations](./041-application-data-locations-handoff.md) | 0.40.0 |
| 042 | [Windows Store distribution, phase one](./042-windows-store-distribution-handoff.md) | Proposed |
| 043 | [Typography roles and prose readability](./043-typography-roles-and-prose-readability-handoff.md) | 0.41.0 |
| 044 | [Keyboard operability](./044-keyboard-operability-handoff.md) | 0.41.0 |
| 045 | [Automated Store submission — Half A](./045-automated-store-submission-handoff.md) | Proposed; accepted 2026-08-25 |

### Tasks

| Task | Handoff | Governing document | Authorized |
|----|---------|--------------------|-----------|
| T061 | [Indexing that can actually be stopped](./T061-indexing-cancellation-handoff.md) | RFC 047 | 2026-10-21 |
| T063 | [Text-size setting: Default / Large / Larger](./T063-text-size-setting-handoff.md) | RFC 052 §2 | 2026-11-04 |
| T064 | [Visible navigation labels](./T064-visible-nav-labels-handoff.md) | RFC 052 §3 | 2026-11-04 |
| T066 | [Detect an ignore whose condition is already met](./T066-retirable-ignore-detection-handoff.md) | RFC 049 §4, §5, §8 | 2026-11-04 |
| T068 | [RUSTSEC-2026-0441, `pin-utils`: wasm32-only](./T068-pin-utils-wasm32-only-handoff.md) | RFC 049 | 2026-11-08 |
| T069 | [Thumbnail phase swallows an unopenable cache](./T069-thumbnail-phase-silent-cache-failure-handoff.md) | RFC 017 | 2026-11-08 |
| T070 | [snora 0.52 → 0.57](./T070-snora-0.57-handoff.md) | — (dependency maintenance; RFC 044, RFC 049 §3) | 2026-11-09 |
| T071 | [Model downloads refuse plain HTTP, redirects included](./T071-https-only-model-downloads-handoff.md) | RFC 021 | 2026-11-09 |
| T072 | [`rustix` unsound and three `quinn` advisories, cleared by lockfile updates](./T072-rustix-and-quinn-advisories-handoff.md) | RFC 049 §3, §4 | 2026-11-14 |
| T073 | [One GUI session script, and a fixtures folder](./T073-gui-session-script-and-fixtures-handoff.md) | — (the owner's GUI test rules) | 2026-11-14 |
| T074 | [The headless layout matrix, and a minimum window size](./T074-headless-layout-matrix-handoff.md) | RFC 053 | 2026-11-14 |
| T075 | [A `SHA256SUMS` file on every release, checked against GitHub's own digests](./T075-release-checksums-handoff.md) | RFC 034, RFC 037 | 2026-11-14 |
| T076 | [Run `arama-cache`'s tests on macOS and Windows, and prove Windows reaps a grandchild](./T076-cache-tests-on-macos-and-windows-handoff.md) | RFC 047 | 2026-11-15 |
| T077 | [The Similar Pairs button says what it is, and why it is off](./T077-similar-pairs-button-readable-when-off-handoff.md) | RFC 052 §4 | 2026-11-17 |
| T078 | [Remove the four unused dependencies](./T078-unused-dependencies-handoff.md) | RFC 049 | 2026-11-17 |
| T079 | [Prove the stale pair-scan guard through the real open path](./T079-stale-pair-scan-test-through-open-path-handoff.md) | RFC 047 §3.3 | 2026-11-17 |
| T080 | [Four new `zip` advisories, and `chrono` unmaintained](./T080-zip-and-chrono-advisories-handoff.md) | RFC 049 §3, §4 | 2026-11-17 |
| T081 | [`pt2safetensors` on `candle-core` 0.11 (in the owner's crate)](./T081-pt2safetensors-candle-0.11-handoff.md) | RFC 049 | 2026-11-17 |
| T082 | [Adopt `pt2safetensors` 0.2.0, and retire the eight `zip` ignores](./T082-adopt-pt2safetensors-0.2-handoff.md) | RFC 049 §3, §4, §8 | 2026-11-17 |
| T083 | [The XDG test passes under the isolation every run uses](./T083-env-xdg-test-under-arama-data-home-handoff.md) | RFC 041 | 2026-11-17 |
| T084 | [Release-candidate evidence for 0.43.0](./T084-release-candidate-evidence-0.43.0-handoff.md) | `docs/src/dev/release.md` | 2026-11-18 |
| T085 | [snora 0.65: Tab and F6 move real focus, and the Phase 0 questions](./T085-snora-0.65-tab-and-f6-handoff.md) | RFC 054 §3.1, §4 | 2026-11-18 |
| T086 | [Every control is a Tab stop](./T086-every-control-a-tab-stop-handoff.md) | RFC 054 §3.2–§3.4 | 2026-11-19 |
| T088 | [Every media subprocess is bounded, and Stop stops the one running](./T088-bounded-media-subprocesses-handoff.md) | RFC 047 §4, §7 | 2026-11-18 |
| T089 | [Files in a stable order, and no file-system calls while drawing](./T089-stable-order-and-pure-views-handoff.md) | RFC 048 §0, §2, §4 | 2026-11-18 |
| T090 | [The pair-scan cancellation test is deterministic](./T090-deterministic-scan-cancellation-test-handoff.md) | RFC 047 §3.3 | 2026-11-30 |
| T091 | [Flathub readiness in arama's own repository](./T091-flathub-readiness-in-arama-handoff.md) | RFC 051 §0, §3, §5 | 2026-11-30 |

**Tasks written before 2026-11-08 are not here.** Until then they were kept in
the working copy's `.git-exclude/tasks/dev-team/` — numbered `001`–`047`, then
`T048` onward once the `T` prefix was introduced. On 2026-11-08 the owner
directed that dev-team work belongs in this directory. The completed tasks stay
where they were, as history; **the six above were still open**, so they were
moved here and completed against the 17-item structure.
