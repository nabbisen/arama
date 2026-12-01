> **AUTHORIZED 2026-12-01** (owner: *"Authorized."*). Written 2026-11-30 by the
> architect, from the owner's updated
> `.git-exclude/rules/project-instructions-rust.md` (*Testing Guidelines*).
>
> **When to start:** once the T086 and T091 reworks (reviews 196, 197) have
> landed on `origin/main`, and before T087. Those reworks touch several of the
> same files. Start from `origin/main` at that point.
>
> **Already moved by other tasks; skip them here:**
> - T090 (review 195) moved
>   `crates/ai/src/pipeline/score/similarity/image.rs` and
>   `crates/ai/src/pipeline/score/similarity/scan_control.rs`;
> - T086's rework (review 196, R5) moves `crates/theme/src/lib.rs`.
>
> §2's re-count at your start is the list that counts.
>
> The local machine resource rules apply (handoffs README).

# T092 Handoff — tests in their own files

## 1. Purpose

Move every inline `#[test]` module into its own file, as the owner's rule now
requires. No test changes what it tests.

## 2. Background

- **The rule** (`.git-exclude/rules/project-instructions-rust.md`):
  - *"Under `src/` directory, separate test modules from implementation."*
  - Good: `src/some_mod.rs` and `src/some_mod/tests.rs`, and when `tests.rs`
    grows too large, submodules under `src/some_mod/tests/`.
  - Bad: *"`#[test]` modules placed inside `src/some_mod.rs`"*.
  - The same line-count splitting applies to `.rs` files under `tests/`.
- **Until now** the rule was size-based: Task 035 (review 128) moved only the
  inline modules over 150 lines. So 18 `tests.rs` files exist, and the inline
  ones below remain.
- **Inline test modules on `origin/main`, 2026-11-30**, with each module's
  approximate length in lines:

  | File | Lines |
  |---|---|
  | `app/src/core/update/cache.rs` | 519 |
  | `app/src/core/update/component.rs` | 26 |
  | `app/src/core/update/keyboard.rs` | 62 |
  | `app/src/core/view.rs` | 54 |
  | `crates/ai/src/pipeline/encode/audio/wav2vec2_config.rs` | 32 |
  | `crates/ai/src/pipeline/encode/audio/wav2vec2_encoder/feature_extractor.rs` | 114 |
  | `crates/ai/src/pipeline/encode/audio/wav2vec2_encoder.rs` | 159 |
  | `crates/ai/src/pipeline/encode/image/clip_encoder.rs` | 187 |
  | `crates/ai/src/pipeline/encode/image/embeddings.rs` | 312 |
  | `crates/ai/src/pipeline/extract/video_extractor.rs` | 162 |
  | `crates/ai/src/pipeline/score/similarity/image.rs` | 172 (T090 may move it) |
  | `crates/ai/src/pipeline/score/similarity/scan_control.rs` | 29 |
  | `crates/ai/src/pipeline/score/similarity/video/video_similarity_calculator.rs` | 108 |
  | `crates/engine/sidecar/src/media/video/video_engine.rs` | 72 |
  | `crates/engine/sidecar/src/runner.rs` | 389 |
  | `crates/theme/src/lib.rs` | 178 |
  | `crates/ui/layout/src/footer/view.rs` | 42 |
  | `crates/ui/main/src/core/components/setup/downloader.rs` | 150 |
  | `crates/ui/main/src/core/views/cache_page/update.rs` | 58 |
  | `crates/ui/main/src/core/views/cache_page/view.rs` | 37 |
  | `crates/ui/main/src/core/views/gallery.rs` | 72 |
  | `crates/ui/main/src/core/views/setup.rs` | 210 |
  | `crates/ui/main/src/core/views/setup/util.rs` | 9 |
  | `crates/ui/widgets/src/dialog/settings_dialog/tab/ai_settings.rs` | `mod presentation_tests` |
  | `crates/ui/widgets/src/dialog/settings_dialog/tab/ai_settings/update.rs` | 96 |
  | `crates/ui/widgets/src/dialog/settings_dialog/tab/file_system_settings.rs` | 75 |
  | `crates/ui/widgets/src/dialog/settings_dialog/update.rs` | 61 |
  | `crates/ui/widgets/src/dialog/similarity_read_outcome.rs` | 34 |
  | `crates/ui/widgets/src/dialog/similar_pairs_dialog.rs` | 183 |
  | `crates/ui/widgets/src/dialog/similar_pairs_dialog/view.rs` | 33 |
  | `env/src/config/settings.rs` | 72 |
  | `env/src/diagnostic.rs` | 39 |
  | `env/src/dir.rs` | 147 |
  | `env/src/file.rs` | 12 |

  Also `crates/ui/main/src/lib.rs` lines 5–10: a commented-out `mod tests`
  template, which is dead text.
- `crates/ai/src/pipeline/encode/audio/wav2vec2_encoder/tensor_coverage_gate.rs`
  is already a separate `#[cfg(test)]` file. It complies, so leave it.
- **Re-count before starting.** T086, T090 and T091 land first and may add or
  move modules. The list to move is whatever
  `grep -rln --include='*.rs' -E '^\s*mod [a-z_]*tests \{' app/src crates env`
  finds, excluding `tests.rs` files and `tests/` directories, at your start.

## 3. Applicable RFC and requirements

The owner's rules file, *Testing Guidelines*. Review 128 (Task 035: how a
module moves without widening visibility). The handoffs README rules.

## 4. Change scope

Every file in §2's list (the module replaced by `#[cfg(test)] mod tests;`), and
the new `…/tests.rs` files. `crates/ui/main/src/lib.rs` (the dead template
removed).

## 5. Explicit non-change scope

- What any test asserts, its name, or its `#[ignore]` reason.
- Production code, beyond replacing the module with its declaration.
- Visibility: **no** `pub`, `pub(crate)` or `pub(super)` widened to make a moved
  test compile. A child module `tests` keeps access to its parent's private
  items, as the inline one had.

## 6. Required implementation

1. **For each module:** cut the body into the new file and leave
   `#[cfg(test)] mod tests;` where it was.
   - `foo.rs` gets `foo/tests.rs`;
   - `lib.rs` gets `src/tests.rs`, because `lib.rs` has no `lib/` directory;
   - a module named other than `tests` (`presentation_tests`) keeps its name:
     `ai_settings/presentation_tests.rs`.

   Keep each file's `use` lines and test-only helpers with the tests.
2. **Large files split** under `…/tests/` by subject, as the rule says when one
   grows too large. Take `cache.rs`'s 519 lines and `runner.rs`'s 389 as the
   candidates, and say how you split them, or why not.
3. **The `tests/` directories** (integration tests): report each file's length.
   Split any whose size Task 035's standard would split, by the same logic.
4. **A guard,** so the rule does not erode: a check that fails if any `.rs` file
   under `app/src`, `crates/*/src`, `crates/*/*/src` or `env/src`, other than a
   `tests.rs` or a file under a `tests/` directory, contains an inline
   `mod … {` whose body holds `#[test]`. Make it a small script beside
   `scripts/check-untranslated-strings.sh`, and **propose** it as a CI step in
   the package: the architect adds the workflow line. Run it once, locally.

## 7. Required tests

- The same tests run, before and after:
  - the count of tests per crate from `cargo test -p <crate> --locked -- --list`,
    **for every crate this touches**, through `scripts/guarded-run.sh`, one
    crate at a time;
  - before and after, the names compared as sorted lists (a moved module changes
    no test path, because `tests` stays `tests`). Report the diff, which should
    be empty.
- `cargo fmt --check`, and `cargo clippy -p <touched crates> --all-targets`.
- **No local full workspace suite.** CI runs it on the architect's pull request.

## 8. Required documentation updates

`docs/src/dev/testing.md`, where it describes where tests live (Task 035's
150-line rule, if it is stated there): the new rule replaces it.

## 9. Acceptance criteria

- No inline `#[test]` module remains under `src/`; the guard proves it.
- The test name lists are identical before and after, per crate.
- No visibility widened.
- fmt and clippy clean; CI green on the pull request.

## 10. Prohibited shortcuts

- Changing a test to make it compile in its new place, beyond `use` lines.
- Widening any visibility.
- Running all crates' tests at once, or in parallel.
- Merging into `main`.

## 11. Module boundaries

Test modules only, in every crate.

## 12. Compatibility constraints

None. Module paths of tests stay the same.

## 13. Security constraints

None.

## 14. Known risks

- **`#[cfg(test)] use` lines in the parent** that only the inline module used
  become unused when the module moves out. Move them too; clippy says which.
- **Merge conflicts** with T086/T090/T091. Hence this task runs last.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Did every test survive the move? | machine | per-crate sorted test-name lists, before and after, and their diff |
| Is any inline module left? | machine | the guard's output |
| Was anything widened? | source | `git diff` filtered for `pub` |
| What did it cost the machine? | machine | the guard script's duration and peak-temperature lines |

### 15.2 Deliverables

Commits on a branch in `.git-exclude/tmp/dev-worktree`, rebased onto
`origin/main`, and the rows above.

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
