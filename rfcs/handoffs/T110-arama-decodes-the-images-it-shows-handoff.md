> **AUTHORIZED by the project owner, 2026-12-29** (*"Yes."*, in answer to
> the architect's proposal: *arama decodes the images it shows itself and
> says in words when a file can't be shown, to run before T108 is
> finished*). Written by the architect from review 208, round 2
> (`.git-exclude/reviewed/208-t108-snora-0.77-review.md`).
>
> **When to start:** now, from current `main` (snora 0.74). T108 is paused
> at `6eda3b5` on `t108-work` and is not touched by this task. Once T110
> is accepted and on `main`, T108 is rebased onto it and finishes its
> R2 to R4. One task at a time.

# T110 Handoff — arama decodes the images it shows, and says in words when a file can't be shown

## 1. Purpose

arama shows images in four places: the gallery, the media viewer's main
image, the media viewer's strip of similar media, and the *Similarity
pairs* list. Today each hands iced a **file path**, and iced reads and
decodes the file itself, on the UI thread, while it lays out and draws.

When that file cannot be decoded, the result depends on the renderer:

- **GPU renderer (wgpu):** the image draws nothing. The user sees an
  empty space and is not told why.
- **Software renderer (tiny-skia):** iced 0.14.0 and 0.14.1 **panic**
  (`Image should be allocated`, `iced_tiny_skia` `raster.rs:146`). The
  first failure is cached as "no image", and the next lookup of the same
  image before the cache is trimmed expects an entry. Layout and draw
  both look the image up, so the panic comes on the first frame. iced
  falls back to tiny-skia where no usable GPU is found, for example in
  some virtual machines and remote desktops. This is upstream iced issue
  #3554, item 2; no 0.14 release fixes it.

So, on today's release, on a machine without a usable GPU, **arama
crashes** when it tries to show:

- a thumbnail that Prune has just deleted, or that was removed by hand;
- a file that was moved, deleted, damaged or made unreadable after it
  was indexed;
- a video opened in the media viewer (its main image is the video file
  itself, which is not an image);
- a pair or strip item with no thumbnail, whose original is a video or
  not decodable.

This task makes arama decode every image it shows **itself, off the UI
thread**. It hands iced only pixels that have already been decoded and
checked, and when a file cannot be shown, **it says so, and why, in
words**.

After this task, no file on disk can crash arama's drawing, on either
renderer, and no empty space is left unexplained.

## 2. Background

**Found in T108 (review 208, round 2).** snora 0.76's `Fitted::cut`
lays a dialog's content out two or three times, to decide whether it
must scroll. That is allowed. It made five of arama's headless tests,
whose image paths do not exist, look the same image up twice, and they
hit the iced bug during layout:

- `control_width_matrix::print_all_control_widths`
- `layout_matrix::similar_pairs_results_long_list`
- `layout_matrix::media_focus_dialog`
- `tab_stop_inventory::media_focus_dialog_has_stops`
- `tier_2_escape_closes_a_real_open_dialog`

The architect decided not to hide this. These tests use no fixture
images, are not ignored, and do not pin snora back. They will pass on
T108 because no missing file reaches the renderer any more.

**The four sites today:**

| Site | File | Image source |
|---|---|---|
| Gallery cell | `crates/ui/main/src/core/components/gallery/image_cell/view.rs:32` | `Handle::from_path(thumbnail_path)` |
| Media viewer, main image | `crates/ui/widgets/src/dialog/media_focus_dialog/view.rs:29` | `Handle::from_path(path)`, where `path` is the opened file, image or video |
| Media viewer, strip | `crates/ui/widgets/src/dialog/media_focus_dialog/view.rs:177` | the thumbnail, or else the original file |
| *Similarity pairs*, two per row | `crates/ui/widgets/src/dialog/similar_pairs_dialog/view.rs:123`, `:139` | `image(PathBuf::from(..))`: the thumbnail, or else the original file |

**What iced does that arama must keep doing.** For a path or bytes
handle, `iced_graphics` 0.14 `image::load` decodes with the `image`
crate and **applies the file's EXIF orientation**, so a phone photo
stored sideways is shown upright. A `Handle::from_rgba` is drawn exactly
as given. When arama decodes, arama applies the orientation. `image`
0.25.10 (locked) has `ImageDecoder::orientation()` and
`DynamicImage::apply_orientation`.

**What iced does with an RGBA handle that can still fail.** In
`iced_graphics` `image::load`, the `Handle::Rgba` branch builds an
`ImageBuffer::from_raw(width, height, pixels)`. If the length is not
`width × height × 4`, that is an error, cached as "no image", and the
same panic follows. A zero width or height returns `Err` without caching
(no panic, but nothing drawn). So arama hands iced **only a non-zero
size whose pixel count matches**, checked in one place.

**Memory.** Today arama holds no pixels; iced holds whatever it decoded.
After this task arama holds the decoded pixels of the previews it shows.
`crates/ui/main/src/core/views/gallery/view.rs` builds a cell for every
file, and making that bounded is RFC 048 §1, Phase 2. Decoding every
thumbnail in the library up front would make arama's memory grow with
the library. So **decoded previews are kept within a byte budget, and
the ones decoded are the ones the user can see** (§6.4). That delivers
the pixel half of RFC 048 §1. The widget-per-file half stays with RFC
048 Phase 2, which can reuse this task's visible-range tracking.

**A pre-existing finding to measure, not fix.**
`crates/cache/src/core/thumbnail.rs` `generate_image_thumbnail` uses
`image::open`, which does not apply EXIF orientation, and the JPEG it
writes carries no EXIF. So a sideways-stored photo is probably shown
upright in the media viewer and sideways in its thumbnail, both today
and after this task. §15 asks for one measurement. Fixing it changes
the cache and needs existing thumbnails regenerated; that is a separate
task.

## 3. Applicable RFC and requirements

- Review 208, round 2, R1 (the cause and the decision).
- RFC 048 §1 (cost bounded by what is visible), its pixel half; §4 (no
  file work in `view()`): decoding leaves the UI thread entirely.
- RFC 054 §3.3, §3.5: the cells keep their focus and roving Tab stop
  unchanged (§5).
- The owner's principles: no state the user can misread (an empty space
  with no reason is one), and the final design rather than a patch.

## 4. Change scope

- **New module `crates/ui/widgets/src/media_preview.rs`**, with
  submodules as needed and tests in `crates/ui/widgets/src/media_preview/tests.rs`.
  It owns decoding, the preview state, the budgeted store and the view
  of one preview (image or words).
- `crates/ui/widgets/Cargo.toml`: `image = { workspace = true }`.
- `crates/ui/main/Cargo.toml`: depend on `arama-ui-widgets`. This adds
  no cycle: `arama-ui-widgets` does not depend on `arama-ui-main`.
  Report `cargo tree -p arama-ui-main -e normal --depth 1` before and
  after.
- The four sites in §2, and the state, messages and update code that
  feed them:
  - the gallery (`crates/ui/main/src/core/views/gallery*`,
    `crates/ui/main/src/core/components/gallery*`);
  - `crates/ui/widgets/src/dialog/media_focus_dialog*`;
  - `crates/ui/widgets/src/dialog/similar_pairs_dialog*`;
  - the `app` wiring that routes their messages and tasks.
- `crates/i18n/src/en.rs`, `crates/i18n/src/ja.rs`: the strings in §6.6.
- `clippy.toml` (new, workspace root): §6.7.
- `CHANGELOG.md`.

## 5. Explicit non-change scope

- **Focus, Tab stops, ids and keyboard behaviour**: unchanged. A cell's
  `mouse_area`, `snora::design::control` wrapper, ids, `on_release`,
  `on_double_click` and `on_right_press` stay exactly as they are,
  whatever the cell shows. The Tab-stop inventory does not change.
- **Cell size**: unchanged. A cell is the same width and height while
  loading, shown, or unavailable. Nothing moves when a preview arrives.
- **snora's version**: stays 0.74. Any snora finding goes to the
  architect.
- **The cache**: thumbnail generation, the database and the cache
  layout are untouched (the EXIF finding in §2 is measured, not fixed).
- **Widget windowing in the gallery** (RFC 048 §1, Phase 2): not here.
- **Video playback or video stills in the media viewer**: not here.
  §6.6 gives a video its own sentence.
- **iced's version**: unchanged; no `[patch]` of iced.

## 6. Required implementation

### 6.1 One decoding function

In `media_preview`, a pure function, with no iced and no UI state:

```rust
pub fn decode(path: &Path, fit: Fit) -> Result<Decoded, Unavailable>
```

- **`Fit::Original`**: full size (the media viewer's main image, which
  has an actual-size view). **`Fit::Cover { side_px }`**: scaled down,
  never up, so that the shorter edge is `side_px`. `side_px` is the
  cell's side in physical pixels: its logical size × the window's scale
  factor. A list cell therefore never holds more pixels than it can
  show, even when its source is a large original.
- **Video**: a path whose extension is in
  `arama_env::VIDEO_EXTENSION_ALLOWLIST` returns `Unavailable::Video`
  without opening the file.
- **Format** by content (`ImageReader::with_guessed_format`), with the
  extension as fallback.
- **Orientation:** take the decoder's `orientation()` before decoding,
  then `apply_orientation` (§2).
- **Limits:** the `image` crate's default `Limits`. A limit error is
  `Unavailable::TooLarge`.
- **Result:** `Decoded { width, height, pixels }`, RGBA8. `width` and
  `height` are non-zero and `pixels.len() == width × height × 4`. A
  decoded zero-size image is `Unavailable::NotAnImage`.
- **`Unavailable`** has exactly these cases, each with one meaning:

  | Case | When |
  |---|---|
  | `Missing` | `io::ErrorKind::NotFound` |
  | `Unreadable` | any other I/O error (permission, a directory given as a file, a device error) |
  | `NotAnImage` | the bytes are not a decodable image, or decode to zero size |
  | `TooLarge` | an `image` crate limit was hit |
  | `Video` | a video extension (above) |

- `Decoded` turns into a `Handle` in one place only:
  `Decoded::into_handle(self) -> Handle`, using `Handle::from_rgba`.
  This is the only `from_rgba` call in the workspace.

### 6.2 Off the UI thread, at most half the cores

- Decoding runs in a blocking worker, never in `update` or `view`.
  Use `tokio::task::spawn_blocking` behind `iced::Task`, or a stream
  through `Task::run`; arama already has both.
- **At most `max(1, available_parallelism / 2)` decodes run at once,
  across the whole app.** Indexing may be running at the same time, and
  the UI must stay responsive.
- A request that is **no longer wanted when its turn comes** (the cell
  scrolled out of view, the dialog closed, the viewer moved to another
  file) is dropped **without decoding**.
- Results come back as messages that name what they are for (path, and a
  generation or request id). **A result that no longer matches is
  discarded**: an older file's image must never appear over a newer
  one.
- Report how you batch results. One message per image is acceptable
  only if you show that a scroll through 2,000 items stays smooth (§15).

### 6.3 One preview state, one view

```rust
pub enum Preview { Loading, Shown(Handle), Unavailable(Unavailable) }
```

- The `Handle` is created **once per decoded image** and kept. `view()`
  clones it and never calls `from_rgba`. A fresh handle per frame would
  make iced re-upload the image every frame.
- **One view function per form, used by all four sites:**
  - **compact** (a cell of a given square size): `Shown` is the image
    with `ContentFit::Cover`, as today. `Loading` is the cell's empty
    frame, with no text, so fast loads do not flash. `Unavailable` is
    the `image-off` icon above the short words *No preview* (§6.6),
    centred, wrapping inside the cell, never wider than it.
  - **full** (the media viewer's main image): `Shown` behaves as today,
    including the double-click actual-size toggle. `Loading` says
    *Loading…*. `Unavailable` gives that case's full sentence (§6.6),
    centred in the image area. The path above it stays as it is today.
    The double-click toggle does nothing visible there.
- A `Loading` or `Unavailable` preview puts **no image widget** in the
  tree.

### 6.4 The budgeted store, and decoding what can be seen

- **`PreviewStore`**: keyed by path, holding `Preview`s and the byte size
  of each `Shown`. It evicts the least recently shown entries when over
  its budget:
  - the gallery: **256 MiB**;
  - each dialog's list (strip, pairs): **64 MiB**, dropped with the
    dialog;
  - the media viewer's main image: one entry; the previous file's is
    dropped when it moves on.

  These are constants with a doc comment saying why, measured in §15.
- **Visible range — corrected 2026-12-30 (review 209, round 4).**
  - **Each cell reports for itself** when it comes into view and when it
    leaves, with iced 0.14's `widget::sensor`
    (`iced_widget-0.14.0/src/sensor.rs`). Use `on_show`, `on_hide` and
    `on_resize`, keyed by the cell's path. An outer sensor with
    `anticipate` of about one screen marks the cell as wanted soon; an
    inner one with no anticipation marks it as in view.
  - The site keeps the two sets and passes them to the store in display
    order. In-view cells are protected from eviction; the margin yields
    first.
  - `on_show` and `on_resize` carry the cell's real size, so `side_px` is
    computed from the size the cell is actually drawn at.
  - **Why this replaced the first design.** This section first said to
    compute the range from the scrollable's `on_scroll` viewport, cell
    size and columns. That was the architect's error. iced sends no
    `on_scroll` while the content fits; the folder headings break a
    uniform grid; and every other change to what is visible (filter,
    thumbnail size, page switch, the side panel, a resize) had to be
    listed by hand. A missed case left cells blank. A sensor fires for
    any cell in view, whatever moved it there, so a missed case can only
    cost memory, never a blank cell.
  - **A sensor sends no `on_hide` when its widget leaves the tree** (the
    page changes, or a filter removes the cell). The site prunes both
    sets at the points where that happens: a map rebuild, a filter
    change, and leaving the page or closing the dialog.
- **Freshness.** Each entry records the file's length and modification
  time when it was decoded. When the gallery's thumbnail map is rebuilt
  (indexing, Prune, a folder change), an entry whose path left the map
  is dropped, and an entry whose length or time changed is decoded
  again. Its old image stays shown until the new result arrives, so
  nothing flickers. Reading length and time happens in the worker,
  never in `view()`.
- **A preview that failed is not retried on every frame.** It is retried
  only when freshness says the file changed, or when its surface is
  opened again.

### 6.5 The four sites

- Each site stops building an image handle and calls §6.3's view with
  its `Preview` from its store.
- After this task, `grep -rn "from_path\|image(PathBuf" crates app` finds
  nothing outside tests and comments, and §6.7 enforces it.
- The strip's and pairs list's "thumbnail, else original" choice stays,
  now passed to `decode` with `Fit::Cover`.

### 6.6 Words

English is the default text. Japanese is the architect's proposal; the
owner may refine it in review. Keys are yours to name, under a
`preview.` prefix.

| Use | English | Japanese |
|---|---|---|
| compact, any `Unavailable` | No preview | プレビューなし |
| full, `Loading` | Loading… | 読み込み中… |
| full, `Missing` | This file can't be found. It may have been moved or deleted. | このファイルが見つかりません。移動または削除された可能性があります。 |
| full, `Unreadable` | This file can't be read. arama may not have permission to open it. | このファイルを読み込めません。開く権限がない可能性があります。 |
| full, `NotAnImage` | This file can't be shown. It may be damaged, or in a format arama can't display. | このファイルは表示できません。破損しているか、arama が表示できない形式の可能性があります。 |
| full, `TooLarge` | This image is too large to show here. | この画像は大きすぎるため、ここでは表示できません。 |
| full, `Video` | Videos aren't played here. To play it, open it in your default app. | ここでは動画を再生しません。再生するには既定のアプリで開いてください。 |

- The compact words wrap inside a 128 px cell (`MIN_THUMBNAIL_SIZE`) at
  the Larger text size, in both languages, with nothing clipped (§15).
- The compact form shows no reason. A double-click or Enter opens the
  file in the media viewer, which gives the full sentence there.

### 6.7 Keep it that way: `clippy.toml`

Add `disallowed-methods` for `iced::widget::image::Handle::from_path`,
`iced::widget::image::Handle::from_bytes` and
`iced::widget::image::Handle::from_rgba`. Each entry's `reason` points to
`media_preview` and this handoff. The single `from_rgba` call in
`Decoded::into_handle` carries
`#[expect(clippy::disallowed_methods, reason = "...")]`.

- If clippy cannot name a path because iced re-exports it, use the path
  clippy resolves. Show the lint firing on a scratch line, then remove
  the line.
- `image(PathBuf)` goes through a `From` impl that clippy cannot
  disallow. Cover it with a test in `media_preview/tests.rs` that scans
  the workspace's non-test `.rs` sources for `image(PathBuf` and
  `image(path` patterns and fails with the file and line. Report what it
  scans.

### 6.8 CHANGELOG

Under `[Unreleased]`, in the user's words. For example: *"Images arama
can't show no longer leave a blank space, or crash arama on computers
without a usable graphics card. arama says why instead: the file was
moved or deleted, can't be read, is damaged, is too large, or is a
video."* Also add one line saying images are now decoded in the
background.

## 7. Required tests

All in `tests.rs` or `tests/` files; no inline `#[test]` modules.

- **`decode`**, one test per case, with fixtures **generated in the test**
  into a `tempfile` directory. No binary files are committed:
  - a PNG and a JPEG written with `image`: `Ok`, with the size and pixel
    count right;
  - **orientation:** a JPEG written with `image` with an EXIF APP1
    segment spliced in after SOI, orientation 6, and a 4 × 2 source:
    the result is 2 × 4, and one marked corner pixel is where rotation
    puts it. Also orientation 1 (unchanged) and 3 (180°);
  - `Missing`; `Unreadable` (a directory as the path; and on Unix, a
    file with mode 000, behind `#[cfg(unix)]`, not ignored); `NotAnImage`
    (random bytes named `.jpg`, and an empty file); `TooLarge` (a PNG
    header declaring dimensions over the limit: craft the header,
    don't allocate); `Video` (a `.mp4` that does not exist still gives
    `Video`, which shows the file is not opened);
  - `Fit::Cover`: a 1000 × 500 source at `side_px` 100 gives 200 × 100;
    a 50 × 50 source is not scaled up.
- **`Decoded::into_handle`** with a `Decoded` whose length does not
  match cannot be built: the constructor is private, and a test shows
  the public path rejects it.
- **Stale results:** the viewer moves from A to B, and A's result arriving
  after B's leaves B shown. Same for a gallery map rebuild.
- **Budget:** filling a store past its budget evicts the least recently
  shown entries first, and the total stays within the budget.
- **Visible range** (corrected 2026-12-30, §6.4): for the gallery, the
  strip and the pairs list:
  - a list that fits on screen is wanted whole, with no scroll;
  - a cell moved into view by the filter, the thumbnail size, the side
    panel, a page switch or a programmatic scroll is wanted;
  - the sets are pruned when cells leave the tree without `on_hide`.
- **On the software renderer, nothing panics.** A headless test that
  draws through `iced_test`, which uses tiny-skia:
  - the media viewer opened on a missing file, its load task run: no
    panic, and the *can't be found* sentence is found;
  - the same on a video path;
  - the pairs dialog with one missing thumbnail and no original;
  - a gallery whose map names a deleted thumbnail;
  - and one real decodable image shown in each, so the `from_rgba`
    path is drawn too.
- **The five tests in §2** pass on `main` before and after, unchanged.
  On `main` they pass today because snora 0.74 lays out once; they must
  not start depending on fixture images.
- **§6.7's scan test**, with a scratch line showing it fails, then
  removed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
  **on the final commit** (CI's stable toolchain).
- `cargo test --locked --no-fail-fast` on the changed crates
  (`arama-ui-widgets`, `arama-ui-main`, `arama-i18n`, `arama` itself).
  The full workspace runs in CI.

## 8. Required documentation updates

- `CHANGELOG.md` (§6.8).
- `media_preview`'s module comment: why arama decodes images itself
  (iced #3554 item 2, the EXIF rule, the RGBA length rule), with the
  budget numbers and where they were measured.
- If `docs/` mentions blank thumbnails or a crash on a missing file,
  update it; report what you searched.

## 9. Acceptance criteria

- No `Handle::from_path`, `from_bytes` or `image(PathBuf)` in non-test
  code, and clippy and the scan test enforce it.
- Each of the four sites shows the image, an empty frame while loading,
  or words when unavailable. Every unavailable case has its own
  sentence in the media viewer.
- The software renderer draws a missing, damaged and video file without
  a panic (§7).
- A sideways-stored photo is upright in the media viewer, as it is
  today.
- No decode runs on the UI thread; at most half the cores decode at
  once; stale results never show.
- Memory held by previews stays within the budgets, measured on a large
  library (§15).
- Focus, Tab stops and cell sizes are unchanged (§5).

## 10. Prohibited shortcuts

- Checking that a file exists, or decodes, in `view()` or just before
  handing iced a path. That is file work in `view()`, and still a race:
  the file can go between the check and the draw.
- `Handle::from_bytes`: iced still decodes it, and a failure still
  panics.
- Catching the panic (`catch_unwind`) or forcing the GPU renderer.
- Fixture image files committed to the repository, or a test changed to
  avoid a missing path.
- `#[ignore]`, `#[allow(...)]` to silence a lint, or an `#[expect]`
  other than the one in §6.7.
- Decoding every thumbnail in the library up front.

## 11. Module boundaries

- `media_preview` knows nothing about the gallery or the dialogs. They
  know only `Preview`, `PreviewStore`, the request and result messages,
  and the two view functions.
- `decode` knows nothing about iced except through `into_handle`.
- No change to `crates/cache`, `crates/ai`, `crates/engine`,
  `crates/theme` or `crates/ui/layout`.

## 12. Compatibility constraints

- MSRV stays 1.88.
- Settings, cache and database are untouched.
- On a machine where every image decodes, the four sites look as they
  do today once loaded, including the media viewer's EXIF-upright main
  image. The one new sight is the empty frame for the moment a
  preview is loading.
- Windows and macOS: CI. `Unreadable` by permission is tested on Unix
  only; on Windows the directory-as-file case covers `Unreadable`.

## 13. Security constraints

- `decode` reads only the path it is given, and never writes.
- Limits come from the `image` crate's defaults, so a crafted file
  cannot make arama allocate without bound. No limit is raised.
- No new dependency: `image` is already in the workspace and the lock
  file. `cargo deny check` passes.
- Evidence contains no user name, home path or e-mail address. Use
  scratch libraries under `.git-exclude/tmp/`.

## 14. Known risks

- **A loading flash.** Cells show an empty frame for a moment. If a
  frame is visible on a normal library at normal scroll speed, report
  it with a capture. Don't add a spinner without the architect.
- **Memory measured wrong.** Report the measured budget use against
  the process's resident memory at both library sizes (§15), not the
  constant.
- **The 128 px cell at Larger.** If *No preview* or プレビューなし cannot
  fit, report it with a capture. Don't shrink the text.
- **clippy path names.** If a `disallowed-methods` path does not match
  because of a re-export, report which path clippy resolved.
- **iced fixes #3554 in a later release.** This task stays: arama would
  still need to say why an image is missing, and to keep decoding off
  the UI thread.

## 15. Required evidence

### 15.1 Evidence plan

| Question | Level | Evidence |
|---|---|---|
| Does each `Unavailable` case occur only when it should? | unit | §7's `decode` tests, output |
| Is a sideways photo upright in the viewer? | unit, real UI | the orientation tests; one capture of the viewer on a phone-style JPEG with orientation 6 |
| Is its thumbnail sideways (the §2 finding)? | real UI | one capture of the same file's gallery cell; recorded, not fixed |
| Does nothing panic on tiny-skia? | unit, real UI | §7's headless tests; one real-window run with `ICED_BACKEND=tiny-skia` (or the name iced 0.14 reads; report it), opening a deleted file, a damaged file and a video in the viewer, and a pairs list with a deleted thumbnail |
| Do the words read right and fit? | real UI | captures of each sentence, en and ja; a 128 px gallery cell showing *No preview* at Larger, en and ja |
| Is decoding off the UI thread and bounded? | real UI | a scratch library of 2,000 generated images: scroll the gallery top to bottom, report whether it stayed smooth, and the peak number of decodes at once (a counter in a debug log) |
| Does memory stay bounded? | real UI | resident memory after scrolling the whole gallery at 2,000 and 10,000 generated images, against today's `main` at the same sizes |
| Does nothing move when a preview arrives? | unit | cell sizes in loading, shown and unavailable states are equal |
| Are focus and Tab stops unchanged? | unit | the Tab-stop inventory unchanged |

### 15.2 Deliverables

The commit, and the rows above, observed.

## 16. Review-request format

A package under `.git-exclude/review-request/` with a `## Entry point`
section: the commit, the `git show` command, and full repo-relative
paths, one per line, to the evidence files.

- Report observed output only; a check not run is recorded as not run.
- **Describe a capture only from what you have measured in it.**
- Heavy runs one at a time, under `scripts/guarded-run.sh`.
- You cannot push: report the commit.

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
