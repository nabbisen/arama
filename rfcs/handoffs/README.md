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

**The local machine's CPU and heat are a budget** (owner's rule, 2026-11-30,
after work on this machine held the CPU and its temperature near their limits).
The authority is the owner's `.git-exclude/rules/project-instructions-rust.md`,
*Local Machine Resource Rules*; it binds the dev team and the architect alike.
How arama applies it:

1. **Every heavy local run goes through `scripts/guarded-run.sh`.** That is a
   build, a test run, clippy, a release build, a real-model run or a GUI
   session. The script:
   - waits while the load average is above half the cores, so there is one
     heavy run on the machine at a time, whichever project it belongs to;
   - waits if the CPU is already at 85 °C;
   - runs the command at niceness 19 (set outright) with idle I/O, and
     `CARGO_BUILD_JOBS` and `RUST_TEST_THREADS` at half the cores (16 here);
   - pauses the run at 85 °C until it is under 70 °C;
   - stops a stalled run;
   - prints the duration and the peak temperature. **Every package reports
     that line** for each heavy pass.

   For example: `scripts/guarded-run.sh -- cargo test -p arama-ai --locked`.
2. **Locally, run only what the change touches:**
   - `cargo fmt --check`;
   - `cargo clippy -p <changed crates> --all-targets --locked -- -D warnings`;
   - `cargo test -p <changed crates> --locked`.

   **Not** the whole workspace suite, and **no** `cargo +<baseline>` build.
   CI runs both on the architect's pull request: `msrv.yaml` runs the minimum
   Rust version's `cargo check` and full `cargo test --workspace`, and `clippy`,
   `fmt`, `audit`, `docs` and the untranslated-strings check run beside it. A
   handoff that still asks for a local full suite or a baseline build is
   superseded by this rule.
3. **One `target/` per working copy, reused.** The dev team works in **one
   long-lived worktree**, `.git-exclude/tmp/dev-worktree`, with its own
   `target/`, and switches branches in it from task to task. Do not create a new
   worktree, and a new 9 GB build, per task. A plant or another revision built
   for a comparison gets its own target, one after another and never at the same
   time, and that target is removed afterwards (the 2026-11-16 rule above).
4. **Local-only passes** run only when the code they cover changed: real model
   downloads, real inference, release builds, GUI sessions, benchmarks.
5. **No stress loops**, no runs "under load", and no repetition beyond what a
   handoff names. **Nothing is left running** after a task.

**Tests live in their own files** (the same rules file, *Testing Guidelines*):
`src/some_mod.rs` with `src/some_mod/tests.rs`, split further under
`src/some_mod/tests/` when it grows. A `#[test]` module written inside
`src/some_mod.rs` is not accepted. New and changed tests follow this now; the
existing inline modules are moved by T092.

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
| T092 | [Tests in their own files](./T092-tests-in-their-own-files-handoff.md) | owner's rules file, *Testing Guidelines* | 2026-11-30 |
| T093 | [Keyboard input that reaches the app under test, and T086's walk](./T093-keyboard-input-into-the-gui-session-handoff.md) | RFC 054 §6; review 196 | 2026-12-01 |
| T094 | [Dependency licences, banned crates and sources checked in CI](./T094-dependency-licences-checked-handoff.md) | owner's licence policy (2026-12-02) | 2026-12-02 |
| T087 | [Collections and the context menu by keyboard; focus that stays](./T087-collections-and-the-context-menu-by-keyboard-handoff.md) | RFC 054 §3.3, §3.5, §3.6, §6; RFC 055 §3.2 | 2026-12-03 |
| T100 | [One cache activity at a time: no delete while indexing or pruning](./T100-one-cache-activity-at-a-time-handoff.md) | RFC 055 §6 Q5, §7 | 2026-12-02 |
| T101 | [snora 0.69: a focus ring you can see on every control, focus kept on the rail, and room around the rail's names](./T101-snora-0.69-handoff.md) | RFC 055 §3.5, §7; RFC 054 §3.1, §3.3 | 2026-12-07 |
| T102 | [snora 0.74: toasts that keep their own time, focus that follows the reader's control, text size that grows the targets too, and disabled controls you can read](./T102-snora-0.74-handoff.md) | RFC 054 §3.3; RFC 052 §2, §4; RFC 055 §1, §7 | 2026-12-15; retargeted to 0.74, authorized 2026-12-22 |
| T103 | [Release-candidate evidence for 0.44.0](./T103-release-candidate-evidence-0.44.0-handoff.md) | `docs/src/dev/release.md`; RFC 054 | authorized 2026-12-15 |
| T104 | [The *Similarity pairs* dialog keeps its *Close* button in view](./T104-similarity-pairs-close-in-view-handoff.md) | RFC 054 §3.3, §5; RFC 053 | authorized 2026-12-16 |
| T105 | [Focus stays on a button after a press that changes the controls around it](./T105-focus-stays-after-a-press-handoff.md) | RFC 054 §3.3, §5; snora 0.69 `keeps_focus` | authorized 2026-12-19 |
| T106 | [snora's text input: fields whose edge, hint and focus you can see](./T106-snora-text-input-handoff.md) | RFC 052 §2; RFC 054 §3.3; RFC 055 §7; WCAG 1.4.11 | authorized 2026-12-22; retargeted to snora 0.78 2026-12-31 |
| T109 | [The release tag also submits arama to the Microsoft Store, checked before anything is published](./T109-store-submission-from-the-tag-handoff.md) | RFC 045 Half B; RFC 042 §3b; RFC 034; RFC 037 | authorized 2026-12-26 |
| T108 | [snora 0.77: snora's stale-focus fix replaces arama's workaround, controls that do not fit are no longer lost, and Tab works by itself](./T108-snora-0.77-handoff.md) | RFC 053; RFC 052 §2.2; RFC 054 §3.1, §3.5; T105 | authorized 2026-12-23; retargeted to 0.76 2026-12-24 and to 0.77 2026-12-27; paused for T110 2026-12-29 |
| T107 | [Packaging checks in arama's CI: the MetaInfo and desktop file stay valid, and a release's version, date and screenshots match its tag](./T107-packaging-checks-in-ci-handoff.md) | RFC 051 §3, §6; RFC 055 §7; `docs/src/dev/release.md` | authorized 2026-12-23 |
| T110 | [arama decodes the images it shows, and says in words when a file can't be shown](./T110-arama-decodes-the-images-it-shows-handoff.md) | review 208 R1; RFC 048 §1, §4; iced #3554 | authorized 2026-12-29 |
| T095 | [The layout foundation: one rhythm, a page frame, a measured form, and checks that only let it get better](./T095-layout-foundation-handoff.md) | RFC 055 §1, §2, §4, §5, §6 Q1, §7 | 2026-12-07 |

**Tasks written before 2026-11-08 are not here.** Until then they were kept in
the working copy's `.git-exclude/tasks/dev-team/` — numbered `001`–`047`, then
`T048` onward once the `T` prefix was introduced. On 2026-11-08 the owner
directed that dev-team work belongs in this directory. The completed tasks stay
where they were, as history; **the six above were still open**, so they were
moved here and completed against the 17-item structure.
