> **AUTHORIZED 2026-12-02** (owner: *"Authorized."*), with the owner's licence
> policy: *"Our app stays at Apache-2.0. MPL-2.0 can be accepted. However, GPL
> and LGPL never."*
>
> **When to start:** after T093 part 2 (review 198), before T092. One task at a
> time. The local machine resource rules apply (handoffs README).
>
> **Nothing under the home directory:** `cargo install` writes to `~/.cargo/bin`
> unless told otherwise. Install with `--root .git-exclude/tmp/tools`.

# T094 Handoff — dependency licences, banned crates and sources checked in CI

## 1. Purpose

CI checks every dependency's licence against the owner's policy on every push
and pull request, using `cargo-deny`. It also checks the crate sources and
banned crates. Then the project can truthfully say: *"The dependencies and
their licences are checked with `cargo-audit` and `cargo-deny`."*

## 2. Background

- **`cargo-audit` already gates advisories:** `.github/workflows/audit.yaml`,
  pinned 0.22.2, with `--deny warnings`. It has 7 ignores, each recorded in
  `.cargo/audit.toml` and in the ledger at
  `rfcs/notes/audit-warning-burn-down.md`.
- **Nothing checks licences.**
- **The architect's tally on 2026-12-02** (`cargo metadata`, all targets):
  - 659 third-party packages, every one with a `license` field.
  - Every one is permissive, or offers a permissive choice.
  - Only-licence exceptions: `option-ext` is MPL-2.0, and `webpki-root-certs`
    is CDLA-Permissive-2.0.
  - **GPL and LGPL appear only as alternatives:**
    - `self_cell` 1.2.2: Apache-2.0 OR GPL-2.0-only;
    - `r-efi` 5.3.0 and 6.0.0: MIT OR Apache-2.0 OR LGPL-2.1-or-later.
  - `cargo-deny` evaluates the SPDX expression, so an `OR` with an allowed
    licence passes.
- **arama's own crates** all take `license.workspace = true`, which is
  `Apache-2.0`.
- **The owner's policy:**
  - **allowed:** Apache-2.0, Apache-2.0 WITH LLVM-exception, MIT, MIT-0,
    BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, BSL-1.0, CC0-1.0,
    0BSD, Unlicense, CDLA-Permissive-2.0, MPL-2.0;
  - **never:** GPL or LGPL, in any version. A dependency whose only choice is
    one of them must fail CI.

## 3. Applicable RFC and requirements

- The owner's licence policy (the banner).
- RFC 049, the advisory gate. Advisories stay with `cargo-audit`.
- The handoffs README rules.

## 4. Change scope

- **`deny.toml`**, new, at the repository root.
- **`.github/workflows/deny.yaml`**, new. It is a separate workflow, for the
  same reason `audit.yaml` gives in its header.
- **`docs/src/dev/workflow.md`** (the CI list, line 113) and
  **`docs/src/dev/release.md`**, if it lists the manual dependency checks.
- **`README.md`**: one sentence (§6.4).

## 5. Explicit non-change scope

- **Advisories are not checked by `cargo-deny`.** Run
  `cargo deny check licenses bans sources` only. One gate, and one ignore
  ledger, for advisories.
- **No dependency change.** If a check fails on today's graph, report it;
  do not change `Cargo.toml` or `Cargo.lock` to make it pass.
- `audit.yaml` stays unchanged.

## 6. Required implementation

1. **`deny.toml`:**
   - **`[licenses]`:**
     - `allow` holds exactly the banner's list;
     - no `exceptions`, unless a package's licence cannot be read. Then add an
       exception for that one package, with a comment saying why;
     - keep the default `confidence-threshold`;
     - leave GPL and LGPL out of `allow`. That is how `cargo-deny` refuses
       them, since its `deny` list was removed. Say this in a comment, quoting
       the owner's policy.
   - **`[bans]`:**
     - `wildcards = "deny"`, with `allow-wildcard-paths = true` for the
       workspace's path dependencies;
     - `multiple-versions = "warn"`. The graph has many upstream duplicates,
       which arama cannot remove alone. Say so in a comment.
   - **`[sources]`:**
     - `unknown-registry = "deny"`;
     - `unknown-git = "deny"`;
     - only crates.io allowed. Today there are no git dependencies.
   - **`[graph]`:** all targets (the default), so a platform-only dependency is
     checked too.
2. **`.github/workflows/deny.yaml`:**
   - on push to `main` and on pull requests to `main`, like `audit.yaml`;
   - **`cargo-deny` pinned** to an exact version, installed with
     `cargo install cargo-deny --version X --locked`. Use the newest release
     that is at least two weeks old, and state it with its release date;
   - `cargo deny --locked check licenses bans sources`;
   - the registry cache, as `audit.yaml` does;
   - a header comment: what the workflow checks, why advisories are excluded,
     and where the policy came from.
3. **A planted failure, so the gate is proven to refuse:**
   - in a scratch copy under `.git-exclude/tmp/`, add a workspace path crate
     with `license = "GPL-3.0-only"` that arama depends on. **No network
     crate.** Run the check and show that it fails, naming that crate.
   - also show that it passes on the real tree;
   - delete the scratch copy afterwards.
4. **`README.md`:** after the licence badge's section or in *Design Notes*,
   one sentence:

   > The dependencies and their licences are checked with `cargo-audit` and
   > `cargo-deny` on every change.

   Link both tools to their workflow files.

## 7. Required tests

- `cargo deny --locked check licenses bans sources` on the real tree:
  - passes;
  - its full output is in the package, warnings included (the duplicate
    versions).
- The planted GPL-only crate fails (§6.3).
- No cargo build or test run is needed. `cargo-deny` reads metadata. **The one
  heavy step is installing `cargo-deny`**, through `scripts/guarded-run.sh`,
  with `--root .git-exclude/tmp/tools`.

## 8. Required documentation updates

`docs/src/dev/workflow.md`, `docs/src/dev/release.md` if relevant, and
`README.md` (§6.4).

## 9. Acceptance criteria

- The policy in `deny.toml` is exactly the owner's.
- The real tree passes.
- A GPL-only dependency fails.
- CI runs the check on pull requests, and it is green on the architect's
  pull request.
- Nothing is installed under the home directory.

## 10. Prohibited shortcuts

- Adding GPL, LGPL, or a broad `exceptions` entry to make something pass.
- `cargo-deny` checking advisories, which would be a second ignore list.
- An unpinned `cargo-deny`.
- Installing into `~/.cargo`.

## 11. Module boundaries

CI configuration, `deny.toml` and documentation only.

## 12. Compatibility constraints

None for users.

## 13. Security constraints

- The `[sources]` check refuses unknown registries and git sources. That is a
  supply-chain gate: keep it at `deny`.

## 14. Known risks

- **`cargo-deny` may not read a licence** from a `license-file`-only package.
  Today none is such. If one appears, add a per-package `clarify` entry with
  the file's hash and a comment, not an exception.
- **`multiple-versions` warnings are noisy.** They stay warnings, so they are
  visible but do not fail the check.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Does the real tree pass the policy? | machine | the full `cargo deny check` output |
| Does a GPL-only dependency fail? | machine | the planted run's output |
| Is the policy exactly the owner's? | source | `deny.toml`, diffed against the banner's list |
| What did it cost? | machine | the guard's lines for the install |

### 15.2 Deliverables

- A commit on a branch in `.git-exclude/tmp/dev-worktree`, rebased onto
  `origin/main`.
- The rows above.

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
