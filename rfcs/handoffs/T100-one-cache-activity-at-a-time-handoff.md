> **SCHEDULED for 0.44.0 by the owner, 2026-12-02** (*"Yes."*, to adding it to
> 0.44.0). **This handoff awaits the owner's authorization.** Do not start
> before the banner says AUTHORIZED.
>
> **When to start:** after T092 (tests in their own files), before T087. One
> task at a time. The local machine resource rules apply (handoffs README).

# T100 Handoff — one cache activity at a time: no delete while indexing or pruning

## 1. Purpose

*Cache delete* can run while indexing or pruning is writing to the same cache.
After this task, the app allows **one cache activity at a time** (indexing,
pruning or deleting):

- buttons for the others are disabled, and say why;
- a request that arrives anyway is refused or deferred by the state itself, not
  only by a disabled button.

## 2. Background

Found in RFC 055's second review (Q5, issue #19).

- **Three things write to the cache folder** (`arama_env::cache_dir()`):
  - **indexing**, which starts from three places:
    - Explorer's folder selection, and the Cache page's *Cache this dir*. Both
      call `cache_page.run_started(path)` and `processing_on()`
      (`app/src/core/update/cache.rs`);
    - **a change to *Media* or *Sub-folders* in Settings**, which calls
      `processing_on()` but **not** `run_started`
      (`app/src/core/update/component.rs`, `TargetMediaTypeChanged` and
      `SubDirDepthLimitChanged`);
  - **pruning**: `prune_task` (`app/src/core/update/cache.rs`);
  - **deleting**: `delete_cache_task`, which empties the folder's contents
    (`app/src/core/update/cache.rs`).
- **The guards today:**
  - *Prune* is disabled while `active_run.is_some() || prune_busy`
    (`crates/ui/main/src/core/views/cache_page/view.rs`). That covers the first
    two starts, but **not the Settings one**: during a run started by a
    *Media* or *Sub-folders* change, `active_run` is empty and *Prune* is
    enabled.
  - ***Cache delete* has no guard** apart from `cache_exists`
    (`crates/ui/widgets/src/dialog/settings_dialog/tab/file_system_settings/view.rs`).
  - Nothing stops indexing or pruning from **starting** while a delete is in
    progress. The delete is an async `Task::perform`, and the Explorer stays
    usable while it runs.
- **The consequence:** a delete during indexing removes the index and the
  thumbnails while the pipeline writes them.
  - On Linux the open database file is unlinked, and that run's work is lost
    without a word.
  - On Windows the locked files fail to delete, and the user gets a
    half-deleted cache with a failure toast.
  - Neither is what the user asked for.
- **The state is spread out:** `App.processing`, `cache_page.active_run` and
  `cache_page.prune_busy` each describe part of the same fact, and they are set
  in separate places that must stay in step. **They already do not:** the
  Settings start sets one and not the other. This is why §6.1 has one state
  and no copies, rather than one more guard.

## 3. Applicable RFC and requirements

- RFC 055 §6 Q5 and §7 (T100).
- RFC 047 (stopping indexing): the single-task rule, where a new run replaces
  the one in flight.
- RFC 054 §3.3: Confirm opens on Cancel, and focus returns.
- The owner's two principles:
  - "finally clean, safe and secure, and robust and sophisticated design";
  - "APIs and UI/UX for users not to be confused or misunderstand".

## 4. Change scope

- **`app/src/core.rs`:** the one state (§6.1), replacing `processing`.
- **`app/src/core/update/cache.rs`:**
  - runs, prune and delete start and end through that state;
  - deferral (§6.3).
- **`app/src/core/update/component.rs`:**
  - *Cache delete* requested and confirmed;
  - the re-check at Confirm (§6.4).
- **`crates/ui/main/src/core/views/cache_page.rs` and `crates/ui/main/src/core/views/cache_page/view.rs`:**
  the page reads the state given to it, instead of keeping `active_run` and
  `prune_busy` of its own.
- **`crates/ui/widgets/src/dialog/settings_dialog/tab/file_system_settings.rs` and `crates/ui/widgets/src/dialog/settings_dialog/tab/file_system_settings/view.rs`:**
  - the button is disabled while busy;
  - a line says why.
- **`crates/i18n/src/en.rs` and `crates/i18n/src/ja.rs`:** the new strings
  (§6.5).
- **Tests:** in the `tests.rs` files that T092 created (§7).

## 5. Explicit non-change scope

- **The button stays where it is**, in Settings → File system. RFC 055's T098
  moves it to the Cache page later, together with its guard.
- **No layout change.** The reason line uses the existing text styles.
- **No change to what delete, prune or indexing do**, only to when they may
  start.
- **No *Stop* for a delete.** It is short, and stopping halfway would leave
  the half-deleted cache this task exists to prevent.

## 6. Required implementation

1. **One state.** In `App`:

   ```rust
   enum CacheActivity {
       Idle,
       Indexing { path: PathBuf },
       Pruning,
       Deleting,
   }
   ```

   - It replaces `App.processing`, `cache_page.active_run` and
     `cache_page.prune_busy`. Each of those becomes a value derived from it,
     not a stored copy.
   - Whatever needs it gets it from `App`:
     - the aside's processing indicator, through `aside.set_processing`;
     - the Cache page's per-row ⏳ indicator, which uses the `Indexing` path;
     - the Settings page.
   - The transitions are methods on one type, and nothing writes the field
     directly:
     - `Idle` → `Indexing`, `Pruning` or `Deleting`;
     - any of them → `Idle`.
   - **Indexing → Indexing stays as today** (RFC 047's single-task rule: a new
     run aborts and replaces the old one).
   - Any other transition that is not from `Idle` is refused. A refusal is a
     value the caller must handle (`#[must_use]`), never a silent no-op.
2. **Buttons follow the state.**
   - *Cache delete* is enabled only when `Idle` and the cache exists.
   - *Prune* is enabled only when `Idle` and its target is valid.
   - *Cache this dir* and each row's re-index stay enabled during `Indexing`
     (they replace the run). They are disabled during `Pruning` and
     `Deleting`.
   - Explorer's folder selection is never disabled; see item 3.
3. **Deferral, for the requests that cannot be refused.**
   - Choosing a folder in the Explorer is navigation; refusing it would
     confuse.
   - A *Media* or *Sub-folders* change is a setting the user has just made.
     It is saved at once, and refusing it would also confuse.
   - Both start indexing **through the same transition**. The Settings path
     stops calling `processing_on()` on its own; it never set the path, and
     that is the bug in §2.
   - What `Indexing { path }` holds for a Settings start: the current
     Explorer folder, which is what that run indexes. Confirm this in the
     code, and report it.
   - During `Pruning` or `Deleting`, the folder is shown, or the setting
     saved, at once. Its indexing is **deferred**: one pending request, and
     the latest wins.
   - The request starts when the activity returns to `Idle`. A failed delete
     or prune also returns to `Idle`.
   - The footer (or the gallery's status line, wherever the indexing status
     appears today) shows the reason while it waits (§6.5).
   - No queue of several requests. The single-task rule already says only the
     latest matters.
4. **The state guards the action, not only the button.**
   - `Confirm` for a delete re-checks the state. If it is no longer `Idle`,
     the delete does not start, and a toast says why.
   - The same applies to a prune request that arrives when not `Idle`.
   - A disabled button is the first guard; the state is the one that holds.
5. **Words** (both languages; `scripts/check-untranslated-strings.sh` passes).
   - **Under the disabled *Cache delete*:**
     - while indexing: "Indexing is running. Stop it, or wait for it to
       finish, to delete the cache.";
     - while pruning: "Pruning is running.".
   - **While indexing waits:** "Waiting for the cache to finish being
     deleted." (or "…pruned.").
   - **The refusal toast:** "The cache was not deleted: indexing started
     first."
   - **The Confirm body** today says "Your original files are not affected."
     Add: "AI models are kept." This is true: models are under
     `local_dir()`, and the delete empties `cache_dir()` only.
6. **Focus.**
   - After a refused Confirm, focus returns to *Cache delete* as it does
     today, even though the button is now disabled. A disabled control is
     not a Tab stop, so check where focus lands.
   - If it is lost, return it to the File system tab button instead, and
     report which.

## 7. Required tests

Headless, in the `tests.rs` files T092 created; no inline modules.

- **The transitions:** every pair of activities, each allowed or refused
  exactly as §6.1 says. Write it as a table test over all 16 pairs, so a new
  variant forces a decision.
- **The buttons:** for each activity, *Cache delete*, *Prune* and *Cache this
  dir* are enabled or disabled as §6.2 says. Check the published message, as
  the tab-stop inventory does, not a style.
- **Deferral:**
  - select a folder during `Deleting`; the run has not started;
  - send `CacheDeleteFinished(Ok)`; the run starts, for the latest folder
    selected;
  - the same with `CacheDeleteFinished(Err)`.
- **The Settings start is a real run:** after a *Media* change, the state is
  `Indexing` with the Explorer's folder, and *Prune* and *Cache delete* are
  disabled. This test fails on today's code; say so in the package.
- **The re-check:** start indexing while the Confirm dialog is open (the
  message, not a click). Then confirm: no delete starts, the refusal toast is
  pushed, and the activity is still `Indexing`.
- **The tab-stop inventory** stays as it is in the idle state. If a count
  changes, report why. Do not adjust a count to make it pass.
- **Cost:** `-p arama` and the changed crates' tests only, through
  `scripts/guarded-run.sh`. Report the duration and the peak temperature.

## 8. Required documentation updates

- **`CHANGELOG.md`**, under *Unreleased*, one entry: "*Cache delete* now waits
  for indexing and pruning: it is disabled while either runs, and says why. A
  folder chosen while the cache is being deleted starts indexing when the
  deletion finishes."
- **`docs/src/user/`:** if a page describes *Cache delete*, one sentence on the
  same.

## 9. Acceptance criteria

- One `CacheActivity` state, and no stored copies of it.
- Delete, prune and the start of indexing are each impossible while another
  activity runs, at both the button and the action.
- Explorer navigation is never refused. Its indexing waits and then starts.
- Every message is in both languages.
- The tests in §7 pass, and the inventory is unchanged or explained.

## 10. Prohibited shortcuts

- A fourth boolean beside the three that exist today.
- Guarding only the button.
- Refusing an Explorer folder selection.
- A queue of several deferred requests.
- Making delete abort a running indexing run on its own. The user asked to
  delete, not to stop; the message tells them how to do both.

## 11. Module boundaries

- `App` owns the state.
- The views receive it, or the values derived from it, and never store their
  own copies.
- `arama_cache` is unchanged.

## 12. Compatibility constraints

- No settings or cache format change.
- The i18n keys are new; existing ones keep their meaning.

## 13. Security constraints

- The delete still empties only `cache_dir()`'s contents.
- Do not widen what it deletes, and do not follow symlinks out of it.

## 14. Known risks

- **The Cache page's per-row indicator** used `active_run` directly. Keep its
  behaviour by deriving it from `Indexing { path }`.
- **`processing` is read in four places** (`app/src/core.rs`, `app/src/core/update/cache.rs`, `app/src/core/update/component.rs` twice).
  Each one reads a value derived from the state, with the same meaning as
  before.
  - The two Settings readers decide whether to start a run. In
    `TargetMediaTypeChanged` and `SubDirDepthLimitChanged`, a change made
    *during* a run does not restart it today. Keep that behaviour, and report
    whether the running pass then uses the new setting.
  - Do not change that behaviour here.
- **The deferral is a new path,** so test both endings of a delete (§7).

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Are the transitions as specified? | headless | the 16-pair table test |
| Do the buttons follow the state? | headless | the button tests |
| Is the action guarded too? | headless | the re-check test |
| Does a deferred run start, for the latest folder? | headless | the deferral tests, both endings |
| Is a Settings-started run guarded? | headless | the Settings-start test, failing before and passing after |
| Are the stored copies gone? | source | `git grep -n "prune_busy\|active_run\|processing:"` before and after |
| What did it cost? | machine | the guard's lines |

No real-window evidence is needed. Every question is answered headlessly.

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
