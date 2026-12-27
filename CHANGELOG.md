# Changelog

All notable changes to arama are documented here.
Releases follow the archive naming `arama-X.Y.Z.tar.gz`.

---

## [Unreleased]

### Security

- **On Linux, a single message from another program on the desktop's
  message bus (D-Bus) could cut arama off from it, or make it use up
  memory.** The D-Bus library arama uses through its toolkit, `zbus`, is
  updated from 5.16.0 to 5.19.2, and `zvariant` from 5.12.0 to 5.15.2
  (RUSTSEC-2026-0724, RUSTSEC-2026-0740, RUSTSEC-2026-0741).
- **On Linux, arama's connection to D-Bus could stop answering.** `zbus` is
  updated again, from 5.19.2 to 5.19.3, for a deadlock (RUSTSEC-2026-0752).

### Changed

- **Images arama can't show no longer leave a blank space, or crash arama
  on computers without a usable graphics card.** arama says why instead:
  the file was moved or deleted, can't be read, is damaged, is too large,
  or is a video. This covers every image arama shows itself: the gallery,
  the media viewer's main image and its strip of similar media, and the
  *Similarity pairs* list.
- **Images are now decoded in the background**, not on the screen's own
  thread, so a large or slow-to-read file never makes arama's window stop
  responding while it loads.
- **Moved to snora 0.77** (from 0.69).
- **A dialog taller than the window now scrolls.**
- **A control with no room of its own is no longer reachable by Tab.**
- **A long toast message now scrolls instead of being cut**, and a toast
  stands aside from the control the keyboard is currently on.
- **A pressed control shows a ring, also when pressed by key** (Enter or
  Space), not only by a click.
- **A disabled control no longer keeps focus** - arama's own workaround for
  this (added for snora 0.69) is removed; snora itself now lets a disabled
  control go.
- **A toast still waits while you are on it, and still leaves once its time
  is up** - now kept by snora itself, not by arama.
- **Focus stays on the item you chose while the gallery fills during
  indexing**, or while the Cache list refreshes.
- **Larger text sizes also make buttons, icons and the focus ring larger**,
  not only the type.
- **A button you cannot use now shows a slash and keeps a readable label**,
  instead of being faded. Buttons with words are a little wider, to leave
  room for that slash.

---

## [0.44.0]

**A release for the keyboard.** Before it, Tab and F6 did nothing in arama, or
only moved a ring with nothing behind it, so most controls needed the pointer.
Now every control can be reached with Tab or F6 and used with Enter, Space or
the arrows. Focus stays where you leave it, is scrolled into view, and can
be seen on every control: a ring around a button or a choice, and a coloured
border around a text field.

### Added

- **Tab and Shift+Tab move between the controls that can take focus,** and
  **F6 and Shift+F6 move between the panels**: the side bar, the page and the
  footer. Enter and Space act on the control that has focus. Every button,
  checkbox, slider and choice can be reached this way. Language, Theme and
  Text size are now one choice group each, chosen with the arrows.
- **The thumbnail grid, the *Similarity pairs* list and the media-focus strip
  are each one Tab stop, moved through with the arrow keys** (Home and End
  too, for the grid and the strip), rather than one Tab press per item.
  Enter or Space opens the item the arrows last left you on, the same as a
  double click. The folder tree is one Tab stop the same way; its arrow,
  Home, End and Space keys work from the keyboard as they always did from
  the mouse.
- **Shift+F10, or the Menu key, opens the right-click menu on the thumbnail
  grid's current item.** The menu stays inside the window, wherever the item
  is.
- **Focus stays where you leave it.**
  - After Enter on a side-bar item, a Settings tab or the folder-tree button,
    focus stays on it, and Tab continues from it.
  - A confirmation opens on *Cancel*, never on the action it is confirming,
    and closing it returns you to the button that opened it.
  - *Similarity pairs* does the same, and now has its own *Close* button.
  - If the button you pressed can no longer be used, focus moves to a
    control near it, never to one that deletes: the other arrow at the end
    of *Sub dir depth* or of the media-focus history, the filter field after
    the filter is cleared, the *Target* field after *Prune*, and the *Filter
    by path* field after the Cache page's refresh or *Stop*. When the ffmpeg
    folder picker closes, focus is back on *Select ffmpeg folder*.
- **Focus is scrolled into view and can be seen.**
  - Focus moved with the keyboard is scrolled into view on every page.
  - Its ring is drawn clear of the control, so it can be seen on a filled
    button, on the active side-bar item, and on a thumbnail at the grid's
    edge.

### Changed

- **The snora design system moves from 0.57 to 0.69.**
  - The side bar's names keep room between their text and the edges of the
    highlight.
  - A toast shows its kind (error, warning, success) by a mark as well as
    by colour.
  - When there are more toasts than the window can hold, the newest that
    fit whole are shown, and the rest wait.
  - Colour corrections to several interface states.
- **Stop now also stops ffmpeg reading a video, at once.** If arama is already
  analysing that video, the analysis finishes first. Either way the video is
  not marked as failed, and it is indexed again next time. A video that hangs
  ffmpeg is given up on after a limit, instead of holding indexing.
- **The files in each folder are listed in a fixed order, by name** (capital
  letters before small, and `10` before `2`). Before, the order could change
  between runs.
- **On Linux, arama's application id is now `io.github.nabbisen.arama`**
  (was `arama`), so it can be distributed through Flathub. The desktop
  launcher entry and icons are renamed to match. **Your settings, cache,
  and models are untouched** - they are stored under the plain name
  `arama`, which did not change. If you had pinned the old launcher entry
  to a dock or taskbar, it will appear unpinned after upgrading; pin the
  new one in its place.
- The *Similarity pairs* list shows each pair's similarity as a percentage,
  as the media-focus strip does.

### Fixed

- ***Cache delete* now waits for indexing and pruning: it is disabled while
  either runs, and says why. A folder chosen while the cache is being deleted
  starts indexing when the deletion finishes.** Wherever you made the choice
  that is waiting - the folder view, *Settings → General*, or the Cache
  page - that screen now says it is waiting, for as long as it is.
- **The setup screen, the file-system settings and the footer no longer query
  the disk on every redraw.**

### Security

Every vulnerability reported against arama's dependencies during this cycle is
fixed: two in `serde_json` (RUSTSEC-2026-0649 and RUSTSEC-2026-0650), and one in
`url` (RUSTSEC-2026-0592). Two yanked crates (`pin-project-lite`,
`owned_ttf_parser`) were replaced. Seven warnings remain tracked, each with its
reason and the condition for revisiting it, in
[the advisory ledger](rfcs/notes/audit-warning-burn-down.md).

### For packagers

- **arama no longer ships AUR package files.** `packaging/linux/PKGBUILD`
  and `packaging/linux/arama-bin/` are removed.
- **Every dependency's licence is checked in CI** (`cargo deny`). arama is
  Apache-2.0; a dependency must be compatible with it (MPL-2.0 is accepted),
  and GPL and LGPL are never accepted.
- The Rust baseline stays at 1.94.

---

## [0.43.0]

**A release about doing what it says, for more people.** Stop now stops: before
this release, indexing and the similar-pairs scan carried on after you asked
them to end, because nothing in them ever paused to notice. Text can be made
larger, the navigation is labelled, and every vulnerability reported against
arama's dependencies is fixed.

**Upgrading needs nothing from you.** Your cache is upgraded in place the first
time 0.43.0 opens it. **Going back to 0.42.0 or older afterwards needs one step,
described under Changed,** because an older arama cannot read the upgraded cache.

### Added

- **A text-size setting.** *Settings → General → Text size* offers Default, Large
  and Larger. The whole interface scales with it, controls and spacing as well as
  text. It takes effect after arama restarts, and says so.
- **The navigation names its pages.** Each icon in the side rail now has its name
  shown beneath it, not only when you point at it.
- **Every release now carries a `SHA256SUMS` file.** Check your download against
  it before extracting; the steps for Linux, macOS and Windows are in
  [Verifying a download](docs/src/users/installation.md#verifying-a-download).
  Each digest is checked against GitHub's own record of the file before the
  release is published.
- **A privacy policy** (`PRIVACY.md`): what arama sends over the network (the
  two model downloads, from Hugging Face, and nothing else) and what stays on
  your machine.
- **An app icon.**

### Changed

- **Stop really stops.** Stopping indexing ends it once the file in progress is
  done, and the folder tree is usable again right away. Closing the *Similarity pairs* dialog ends its scan,
  which now shows its progress while it runs. A scan you closed can no longer
  deliver its late result into one you opened afterwards.
- **The *Similarity pairs* button says why it is off.** It is available once
  indexing has finished, and until then it reads *"Available when indexing
  finishes"* rather than sitting greyed out with no explanation. Disabled, it is
  still readable.
- **The window has a minimum size, 760 × 520,** below which the layout would
  cut off its own content. Its title is now just *arama*, and on Linux the
  window is identified as `arama`, so desktop environments match it to its icon.
- **Model downloads refuse plain HTTP, redirects included.** They were always
  HTTPS and checked against pinned SHA-256 digests. Now an insecure redirect is
  refused too, rather than followed.
- **The cache database is upgraded to a newer format** (`localcache` 0.26.2).
  This brings SQLite 3.54.1, which fixes CVE-2026-119375 (uninitialized memory
  returned from a query on a crafted database file).

  **The upgrade is one-way.** arama 0.42.0 and older cannot read the upgraded
  cache. They leave it untouched and say so (*"Cache reload failed"*), but show
  no thumbnails while it is there. **To go back to 0.42.0, choose
  *Settings → File system → Cache delete* in it, then restart it.** It indexes
  your folders again from the start. The *Cache* page's own per-folder actions
  cannot open the upgraded cache, so use the button in Settings. For a version
  older than 0.42.0, quit arama and delete the `cache` folder yourself instead;
  it is in your platform's cache location, listed under
  [Data locations](docs/src/users/installation.md#data-locations). Your
  settings, your models and your media files are not affected.
- **Building from source needs Rust 1.94 or newer** (was 1.91). The model
  library arama uses, `candle`, needs 1.94 in its current release on x86_64.
- **Visual refinements** from the snora design system (0.42 → 0.57): small
  changes to spacing and toast sizes.

### Fixed

- **Indexing no longer finishes silently with nothing when the cache cannot be
  opened.** A cache that could not be opened (no permission, a full disk, a
  damaged file) made indexing look finished while it had produced nothing. It now
  tells you.
- **Japanese text in the footer is no longer clipped,** and the layout is now
  checked automatically in both languages, every theme and text size, and three
  window sizes.

### Security

Every vulnerability reported against arama's dependencies during this cycle is
fixed: in `rustls` and `rustls-webpki` on the model-download path, `tokio`,
`rustix`, `quinn-proto`, `quick-xml`, and eight in `zip` below 9.0, which is now
gone from arama entirely. The `zip` fix came through
[`pt2safetensors`](https://crates.io/crates/pt2safetensors) 0.2.0, the
model-conversion crate arama depends on. Two yanked crates (`clipboard-win`,
`async-executor`) were replaced. Seven warnings remain tracked (six unmaintained
crates, and one unsound function in `lru`), each with its reason and the
condition for revisiting it, in
[the advisory ledger](rfcs/notes/audit-warning-burn-down.md).

### For packagers

- Arch Linux packaging files (`PKGBUILD`s for `arama` and `arama-bin`, a desktop
  entry and icons) are in `packaging/linux/`.

---

## [0.42.0]

**A release about not losing your work, and about arama describing itself
honestly.** A single click could delete hours of indexing with no confirmation
and no way to tell whether it had worked. Separately, the documentation
described an audio capability arama does not implement, and understated the disk
space it needs by roughly four times.

**One action is required when upgrading: your videos will be re-indexed once.**
Images, settings, thumbnails and your media files are untouched. The reason is
in Changed, below.

### Added

- **A Microsoft Store package is now built and verified for every release.**
  Previously the Store version was assembled by hand; it is now produced by the
  same workflow that builds every other download, installed and launched on a
  clean machine before the release is published, and checked for the same
  guarantees as the rest — no bundled ffmpeg, and a version that cannot drift
  from the release it claims to be.

### Changed

- **Audio matching for videos was computing its numbers wrongly, and now is
  not.** arama compares a video's audio alongside its frames. One step of that
  calculation — a normalisation the model's own configuration asks for — was
  being skipped, and any audio segment that failed to process was being folded
  into the result as silence rather than left out. Both are corrected.

  **This is why videos are re-indexed once on upgrade.** Numbers computed by
  0.41.2 and earlier cannot be meaningfully compared against ones computed now,
  and nothing downstream could tell them apart, so the old ones are discarded
  rather than silently mixed with the new. Image results are unaffected and are
  kept.

- **Toast messages are easier to read.** Warning text is now dark on its amber
  background rather than white — it previously fell below the WCAG AA contrast
  floor — and the dismiss "×" no longer fades when you are not pointing at it.

### Fixed

- **"Cache delete" now asks first, and tells you what happened.** It deleted
  everything immediately on one click, with no confirmation, and then said
  nothing at all — success and failure looked identical, and the page went on
  showing thumbnails for files that were gone. It now confirms first, states
  plainly that your original files are not affected, reports the outcome either
  way, and empties the cache directory instead of removing it.

- **Two crashes reachable from ordinary media.** A video whose duration could
  not be read as a sensible number, and a frame that arrived shorter than
  expected, each ended the indexing pass abruptly. Both are now counted as
  failures of that one file and reported, like every other extraction failure.

- **The documentation described arama inaccurately in several places.**
  The models need about **938 MB**, not the ~700 MB stated, and setup requires
  roughly **3 GB** free rather than the ~750 MB documented — a user with 1 GB
  free was following the documentation into a refusal they could not diagnose.
  Audio matching is described by what it actually does rather than as a
  capability arama does not implement. The stated default for **Include video**
  was wrong, and four claims about pausing, cancelling and progressive results
  described behaviour that does not exist yet.

---

## [0.41.2]

A fix-only release for Windows users, and the fix is one every Windows user has
seen since arama first shipped a Windows build.

Nothing changes compatibility with existing cache, settings, or media data, and
no action is required when upgrading.

### Fixed

- **The Windows build no longer opens a console window behind arama.** Every
  Windows release arama has ever published was, technically, a console
  application with a GUI drawn on top of it — Windows showed an empty black
  window alongside it on every launch. A release build's window is now the
  only thing that opens; a debug build keeps its console, where it is still
  wanted. Startup and error diagnostics that used to rely on that console on
  Windows are now written to a `diagnostic.log` file in arama's data
  directory instead, so they remain discoverable without one.

---

## [0.41.1]

A fix-only release, and the fix is the first thing a new user sees.

Nothing changes compatibility with existing cache, settings, or media data, and
no action is required when upgrading.

### Fixed

- **The setup wizard's model download progress bar now moves.** Previously it
  showed "Downloading 0.0%" for the entire transfer (the CLIP model is about
  577 MB) and then jumped straight to "Ready" — the UI only ever learned
  about a download's start and its end, never anything in between. It now
  receives live byte counts as the transfer proceeds and the bar advances
  with them. When a download's real size can't be determined up front, the
  bar is not shown at all and the bytes downloaded so far are reported
  instead, rather than a fabricated percentage.

---

## [0.41.0]

**arama can be used from the keyboard.** That is the release in one line, and
it was not true before: Escape did not close a dialog, no key moved focus
anywhere, and every one of arama's controls was reachable by mouse alone.

Text also has a shape now, and — if you read arama in Japanese — the parts of it
that were still English are not any more.

Nothing changes compatibility with existing cache, settings, or media data, and
no action is required when upgrading.

### Added

- **arama can now be used from the keyboard.** Previously nothing installed a
  keyboard subscription at all: a dialog could only be closed with the mouse,
  and there was no way to move between the side rail, the main area and the
  footer without clicking into them.

  - **Escape** closes an open dialog, or a context menu if one is open instead.
  - **F6** (**Shift+F6** to go backward) moves between the side rail, the main
    area and the footer, wrapping around. A hint in the footer ("F6 switches
    panels") says so, since nothing else in the application would.
  - Wherever focus currently is, a coloured border marks it — both colour and
    thickness change with the current theme, including both high-contrast
    presets, so the indicator does not rely on colour alone.

  Arrow-key movement inside the photo grid, and keyboard shortcuts for actions
  like delete or prune, are not part of this — this is about being able to
  reach every part of the window, not about being fast once you're there.

### Changed

- **Text you read has a shape now.** arama drew almost everything at one size:
  a dialog's title looked the same as the paragraph under it, and nothing set
  line spacing anywhere, so wrapped sentences sat closer together than they
  should. Titles, ordinary prose and small secondary text are now distinct, and
  anything that wraps has room to breathe between lines.

  **Most text is unchanged in size** — arama's default already matched what the
  design system asks for. What changes is the difference *between* kinds of
  text, and the spacing inside paragraphs. That difference is larger in Japanese
  than in English, because the characters are denser.

- **The note explaining the high-contrast themes is readable.** It was the
  smallest text in the application and also the faintest — a paragraph about an
  accessibility feature, set below the size and contrast that feature exists to
  provide. It is now ordinary size at full contrast.

- **snora 0.38.0 → 0.39.1.** `snora-design`'s presets, surfaces and palette
  are byte-identical across the range; the only source difference is a
  doc-comment on `Typography::title_line_height`. Drop-in. The direct
  `snora-core` dependency added for RFC 044's frame-level focus navigation is
  removed — `FocusZone`, `Cycle`, `ZonePresence` and `next_zone` now resolve
  through `snora::focus`, which 0.39.0 re-exports.

- **Clippy is clean again, and CI now runs it.** A lint that ships in a
  newer Rust release than this project's minimum (`chunks_exact_to_as_chunks`,
  Rust 1.98) had sat undetected against a stale per-crate cache for two
  days despite being required by every review's own gate check —
  `crates/ai`'s raw-PCM-to-`f32` decode now uses `as_chunks` (verified
  byte-identical output for every input length, including one not a
  multiple of the chunk size). A new CI workflow now runs
  `cargo clippy --workspace --all-targets --locked -- -D warnings` on
  every push and pull request, deliberately on a moving stable toolchain
  rather than the pinned minimum-supported-Rust-version baseline, so a
  lint introduced after that baseline is caught in review instead of
  accumulating silently on a developer machine.

### Fixed

- **The footer's thumbnail-size label and file/directory counts are now
  translated.** In Japanese, "Thumbnail size" and the "N files (N dirs
  scanned)" text stayed in English no matter what — the one part of the
  window that is always visible was also the one part never localized.

- **The footer's directory count no longer reads the file count.** Whether
  it said "dir" or "dirs" was decided by how many *files* were found, not
  how many directories were — so a single directory holding more than one
  file always reported "dirs" for itself, and several directories holding
  one file between them reported "dir". The label is now derived only from
  the directory count and, matching how arama already reports counts
  elsewhere (the cache page), no longer varies by singular/plural at all —
  in either language. The exact wording most people would have seen (a
  handful of files in one directory) is unchanged; what's fixed is that the
  count shown next to "dir(s)" can no longer come from the wrong number.

- **Every toast, startup notice, context-menu label, and the folder-picker
  dialog title are now translated.** In Japanese, every error, warning and
  success message arama reports — a failed cache reload, a completed cache
  prune, an unreachable settings location, an interrupted first-run data
  migration — stayed in English no matter what, because the footer was the
  only part of the window anyone had checked. Toasts and startup notices
  are transient, so this was invisible to a screenshot the way the footer's
  own gap was not, but a Japanese-locale user was seeing English for every
  error the application ever reported.

  Values that carry no meaningful translation — a filesystem path, another
  library's own error text — still appear as themselves inside the
  translated sentence around them. `arama_i18n::t_with` is new
  supporting infrastructure for this: a translation can place a supplied
  value anywhere its own word order calls for, rather than the call site
  always appending it at the end.

  `crates/ui/layout/src/footer/model_loader.rs`, an untranslated,
  unreferenced leftover file that could not have been reached by any
  build, is deleted.

---

## [0.40.1]

A fix-only release. Nothing changes compatibility with existing cache,
settings, or media data, and no action is required when upgrading — though if
you have old files in a `.arama-local/bin/` folder beside an arama executable
from before 0.40.0, the Security note below concerns you.

### Changed

- **Dialog edges and the dimmed background behind them are easier to see.**
  arama's design system raised the contrast of the line around dialog cards, and
  strengthened the shading drawn over the gallery while a dialog is open. Both
  are accessibility repairs: the old dialog edge sat below the level a boundary
  needs to be reliably visible, and on the light theme a dialog card was close
  to indistinguishable from the shading behind it.

  You will notice this most on the light and dark themes. **The two
  high-contrast themes are unchanged** apart from the shading, which is
  slightly stronger everywhere — they already drew their edges well above the
  threshold.

  Nothing else about arama's appearance changes, and nothing you have stored is
  affected.

### Security

- **arama stopped recognising its own old managed-ffmpeg folder, and 0.40.0 is
  where that started.** Versions before 0.40.0 could download an
  `ffmpeg`/`ffprobe` pair into `.arama-local/bin/` beside the executable. arama
  no longer acquires ffmpeg itself, and it is supposed to refuse those old
  downloads — both by never picking them up automatically and by telling you
  plainly, if you point it at that folder, that it is an unsupported legacy
  location rather than a normal choice.

  Moving arama's data to standard per-user locations in 0.40.0 also moved the
  path this check looked at, to a folder that has never contained an ffmpeg
  pair. So between 0.40.0 and this release the refusal did not cover the folder
  it exists for. If you upgraded from an earlier version and selected your old
  managed folder, arama would have accepted that pair instead of explaining why
  it should not — you lost the explanation, not just the refusal.

  The check now covers the real folder again, regardless of where arama keeps
  its data, and a test holds it there. **This does not delete anything.** Old
  files stay where they are and remain yours to remove; after installing your
  own ffmpeg pair you can delete them if you no longer want them.

### Fixed

- **The documentation still described where arama kept your files before
  0.40.0.** Every user-facing page — installation, FAQ, cache, settings, and
  the README — told you to look beside the executable for settings, models and
  cache, which 0.40.0 had already stopped doing. Anyone trying to back up their
  cache, reclaim the several hundred megabytes the models take, or find a
  missing settings file was sent to a folder that no longer exists.

  All of it now describes the real locations, per platform, with the one-time
  first-run move documented where you would look for it. References to where
  *older* versions kept things are kept and dated, because those files may still
  be on your disk.

---

## [0.40.0]

**Before you upgrade:**

- **Your settings, downloaded models and cache move to standard per-user
  locations on first run.** The move is automatic and nothing is discarded —
  your indexed library does not need rebuilding. If you have been launching
  arama from more than one directory, note that settings previously followed the
  directory you launched from; after this release there is a single
  configuration, and the one adopted is whichever the migration finds first.

Nothing else changes compatibility with existing cache, settings, or media data.

### Changed

- **arama now stores its data where your operating system expects it.**
  Settings, downloaded models, and the cache previously lived beside the arama
  executable — and the settings file actually followed whichever directory you
  happened to launch arama from, so starting it from a different place could
  silently give you a different configuration. All three now use the standard
  per-user locations for your platform: settings in the usual configuration
  directory, models and cache in local (non-roaming) application data, so a
  several-hundred-megabyte model is never synchronised into a roaming Windows
  profile.

  **Your existing data moves with you.** On the first run after upgrading,
  settings, models and the cache are relocated automatically — nothing is
  discarded and no re-indexing is required. If a relocation cannot be completed
  you are told, rather than being left to discover it. The resolved locations
  are reported at startup so they can be found without guesswork.
- **Routine dependency maintenance.** `snora` moved from `0.29.0` to `0.33.0`,
  and arama stopped requesting its `widgets` feature — nothing in arama used it.
  No behavior change: the release binary is byte-identical across the version
  bump, and a rendered dialog capture is unchanged to the byte after the feature
  was dropped. Source builds resolve one fewer crate.

---

## [0.39.1]

A fix-only release. Nothing changes compatibility with existing cache,
settings, or media data, and no action is required when upgrading.

### Security

- **`webbrowser` moved from 1.2.1 to 1.2.4**, closing RUSTSEC-2026-0257 — Unix
  `BROWSER` handling allowed browser argument injection. arama opens external
  links through this crate. No arama code changed; the advisory was published
  after 0.39.0 shipped and was caught by the release gate.

### Fixed

- **"Install ffmpeg" was the one thing arama would not tell you.** When ffmpeg
  was genuinely not installed, a single stale entry anywhere in `PATH` — a
  folder listed but never created, which is ordinary on Windows and happens
  everywhere — caused arama to report a filesystem error and suggest checking
  permissions, instead of saying ffmpeg was missing. A directory that does not
  exist is now treated as an entry to skip rather than a fault to report, so
  the message you get is the one you can act on. When a real access or identity
  problem does occur, the wording now differs between automatic discovery and a
  folder you selected yourself, since "check this folder's permissions" is only
  advice you can follow in the second case.
- **ffmpeg was undiscoverable on Windows machines with a long `PATH`.** The
  automatic search stopped after the first 64 `PATH` entries, so an installed
  ffmpeg sitting beyond that point was never examined — its position, not
  anything about it, decided whether arama could find it. Long `PATH`s are
  ordinary on Windows; a current CI runner has 78 entries. The Windows limits
  are now 256 entries and 128 candidates, measured to cost tens of milliseconds
  against a six-second budget. macOS and Linux are unchanged, where a
  platform-specific fallback means the limit was never reachability-blocking.
- **Modal dialogs were invisible as modals on the high-contrast dark theme.**
  On that preset the background is pure black, and the backdrop drawn behind a
  dialog was a fixed 40% black — which over pure black composites to pure
  black. The result was a dialog whose content appeared over an apparently
  unchanged screen, with no dimming and no frame to show that anything modal
  had opened. This affected the preset chosen by users who most need visual
  clarity. Dialogs now sit on a card, and the backdrop is derived from the
  active theme rather than fixed, on every preset.
- **Dialog text is legible over image content.** Messages such as "No similar
  items found." previously rendered directly over gallery thumbnails, readable
  only where they happened to land on plain background.

---

## [0.39.0]

Nothing in this release changes compatibility with existing cache, settings, or
media data, and no action is required when upgrading.

### Fixed

- **The similarity dialogs no longer go silent when there is nothing to show.**
  A Similar Pairs dialog that found no matches previously rendered no text at
  all — indistinguishable from one still loading, which is what a first-run
  user with unindexed media would most often have seen. Both dialogs now always
  say which is true: results, a read failure, nothing indexed yet, nothing
  similar found, or video comparison skipped because no ffmpeg/ffprobe pair was
  available.
- **A failed release can no longer publish an incomplete one.** The release
  workflow now creates each release as a draft, attaches every asset, verifies
  the expected count, and publishes only as its final action. Previously the
  release was published before its assets were attached, so a failure in
  between left a visible release with missing or no assets — which is what
  happened during the 0.38.0 cut before it was caught and corrected.
- **Release notes can no longer be silently replaced.** A tag annotation larger
  than 64 KB could quietly fall back to an auto-generated commit list instead
  of the hand-written notes, with nothing reported. Both the detection and the
  archive-layout check no longer depend on pipelines that can fail unnoticed.

---

## [0.38.0]

**Before you upgrade:**

- **Executable release assets are produced again.** 0.37.0 shipped with its
  source archive only; if you install arama from a release binary, 0.37.0 had
  nothing for you to download. 0.38.0 restores that channel. Nothing in this
  release changes compatibility with existing cache, settings, or media data.

### Fixed

- **Similarity results no longer hide read failures.** When the cache cannot
  be read, the similar-pairs and focus dialogs previously showed an empty
  result that looked exactly like "nothing similar was found". Both now show
  a single inline message — "Some files could not be read; results may be
  incomplete." — and still display whatever results were obtained. An empty
  cache, an unindexed item, and a missing ffmpeg toolchain are unaffected:
  those are ordinary states, not failures, and stay silent.
- **Windows executable build.** `app-json-settings` moved from `2.3.0` to
  `2.5.1`, fixing a Windows-only compile error (`2.3.0` and `2.4.0` did not
  compile for that target). This is the difference between arama having
  Windows executable release assets and not having them.

### Security

- **Audit warning burn-down.** `event-listener` moved from `5.4.1` to `5.4.2`,
  resolving RUSTSEC-2026-0221 (an unsound `!Send` tag crossing thread
  boundaries via `StackSlot`). No ignore or override was needed.

### Changed

- **Executable releases are now built and published by tag push.** 0.37.0
  shipped with its source archive and no executable assets at all, because
  the release channel depended on the release event type, on a trigger edit
  having propagated, and on the tag already containing the right workflow —
  three independent ways to produce nothing, each looking identical to
  success. Pushing a version tag now builds all five variants first and
  creates the release only if every one succeeds, so a failed build leaves no
  release rather than a release missing binaries. Re-running is safe, the
  attached asset count is verified, and a tag whose version disagrees with
  the manifest is rejected before anything is built.
- **Routine dependency maintenance.** `localcache` moved from `0.21.0` to
  `0.21.2`; the resolved `rusqlite`/`libsqlite3-sys` chain RFC 033 selected
  is unchanged, and the cache suite including the `ReadPool` poisoning tests
  passes unmodified. No behavior change.

---

## [0.37.0]

**Before you upgrade:**

- **FFmpeg is no longer downloaded by arama, on any platform.** If you are
  upgrading from an earlier release on Linux or Windows and relied on
  arama's managed ffmpeg download, video processing stops working until you
  install a matching `ffmpeg`/`ffprobe` pair yourself, through a trusted
  source for your platform. arama then discovers it automatically, or you
  can point it at the install folder from Setup or Settings → AI. Image
  browsing and search are unaffected. See "External ffmpeg authority" below.
- **Rust baseline raised from 1.90 to 1.91.** This affects source builds and
  `cargo install`. Executable-release users are unaffected. See "Rust
  contributor baseline" below.

Nothing else in this release changes compatibility with existing cache,
settings, or media data.

### Changed

- **Image similarity search dependency strategy.** Image similar-pairs search
  now uses exact bounded pairwise scoring and returns the top 50 image pairs
  globally, removing the unmaintained `hnsw_rs` dependency and its transitive
  `bincode` 1.3 audit warning.
- **Dependency modernization.** The first-party Candle AI stack now uses
  `candle-core`, `candle-nn`, and `candle-transformers` 0.11.
- **Rust contributor baseline.** Source-build and `cargo install` routes now
  declare and verify Rust 1.91 as arama's contributor-setup baseline
  (`[workspace.package].rust-version`), enforced on every push and pull
  request by a new, narrowly-scoped CI job. Executable release users are
  unaffected.
- **External ffmpeg authority.** arama now discovers and validates a
  user-provided `ffmpeg`/`ffprobe` pair on every supported platform. The
  setup and Settings flows no longer offer an arama-managed executable
  download, and video consumers use only the validated toolchain captured by
  application authority.
- **Cache capacity controls.** The Cache page now distinguishes source
  media size from actual cache footprint and adds explicit manual
  pruning toward a one-off MiB target. The prune pass removes orphan
  thumbnails first, then oldest recorded cache entries, and reports when
  SQLite database bytes keep a target unreachable without compaction.
- **Cache lifecycle.** The retired v1 cache migration path has been
  removed. arama now ignores legacy v1 cache databases and rebuilds
  current v2 cache entries lazily; the migration-only `rusqlite`
  dependency and v1 environment helpers were removed with the shim.
- **Cache page relative times.** The cached-at column now renders relative
  labels such as "2 days ago" instead of absolute local timestamps.
- **High-contrast theme completion.** `arama-theme` now builds the iced base
  theme from the active Snora token palette, so standard iced widgets receive
  the mapped high-contrast core colors instead of falling back to the built-in
  light/dark palettes.
- **Architecture doc reconciliation.** Current developer docs now reference
  `snora` 0.25 and document the reviewed first-party `unsafe` SafeTensors
  memory-mapping boundary; production AI/setup comments were translated to
  English while locale strings and historical records remain unchanged.

### Security

- **Image codec dependency minimization.** The workspace now disables default
  `image` codecs and uses `iced`'s `image-without-codecs` feature while
  explicitly enabling only the accepted PNG, JPEG, WebP, GIF, and BMP formats.
  This removes the active AVIF/ravif/rav1e dependency path from arama's image
  stack without changing the image extension allowlist.
- **Cache read-pool integrity.** `localcache` moved from `0.20.0` to `0.21.0`,
  fixing a Rust-toolchain resolution defect in the prior release and
  replacing `ReadPool`'s silent poisoned-guard recovery. A panic during a
  parallel cache read (e.g. a similarity-scoring fan-out) can no longer
  surface abandoned state as if it were valid cached data: the affected
  connection is withdrawn from use, and a read left with no healthy
  connection reports a truthful error rather than silently recovering.
- **Cache serialization dependency strategy.** RFC 023 keeps the current
  `localcache`/bincode-backed cache payload path unchanged because no
  published or local bincode-free `localcache` dependency route is available
  yet. No cache payload migration, JSON switch, workspace patch, or cache-engine
  replacement is included.
- **Audit warning burn-down.** Updated locked transitive dependencies to resolve
  current RustSec warnings for `anyhow` 1.0.102 -> 1.0.103 and `memmap2`
  0.9.10 -> 0.9.11. The remaining allowed warnings are tracked as transitive
  dependency-owner issues rather than new broad audit ignores.
- **First-run artifact verification.** Hugging Face model downloads now use
  pinned repository revisions and SHA-256 checks before downloaded weights are
  accepted. Executable acquisition was removed: arama does not download or
  redistribute ffmpeg on any supported platform.

### Fixed

- **Startup fatal-boundary resilience.** The binary now returns top-level
  `iced::Result` startup failures instead of discarding them, startup local
  setup validation failures become visible toasts, the infallible gallery
  constructor no longer uses an `expect()`, and invalid saved root directories
  open a usable shell without starting the cache pipeline.
- **AI/video pipeline resilience.** Video indexing now treats frame/audio setup
  and extraction failures per modality, continues unrelated files after
  per-file failures, reports partial indexing with warning toasts, removes the
  video cache writer ffmpeg `expect()`, and applies an explicit partial-video
  similarity matrix for image-only/audio-only cache entries.
- **Visible recoverable error UX.** Settings load failures now warn and fall
  back to default in-session settings, settings save failures surface as error
  toasts instead of panicking, and Cache page reload failures render inline
  without replacing stale rows with a false empty state.
- **Cache UI error resilience.** Cache page reloads, thumbnail map refreshes,
  embedding completion, and File System settings disk/cache-directory checks
  now handle local path and cache reader failures without panicking.
- **Similarity dialog error resilience.** Focus-view and similar-pairs cache
  lookup failures now degrade to empty or partial result sets instead of
  panicking when cache paths, readers, ffmpeg paths, or individual lookups fail.
- **Setup/download error resilience.** First-run setup now surfaces local path,
  disk-space inspection, model path resolution, and local ffmpeg command path
  failures as recoverable setup errors instead of panicking.

### Tests

- Added regression tests for video cross-max similarity scoring and setup
  downloader progress/error state transitions.

---

## [0.36.2]

### Changed

- **Release gate recovery.** Strict default-feature clippy is clean
  (`cargo clippy --workspace --all-targets -- -D warnings`), and the
  developer/release docs now distinguish the CPU release gate from
  all-features CUDA verification. `cargo audit` now has an explicit
  `.cargo/audit.toml` policy for temporary reviewed advisory exceptions.

### Security

- Updated locked transitive dependencies to resolve blocking RustSec
  advisories: `crossbeam-epoch` 0.9.18 → 0.9.20 and `quinn-proto`
  0.11.14 → 0.11.15.
- Added a scoped temporary audit ignore for the two `quick-xml 0.39.4`
  advisories that currently enter through `wayland-scanner 0.31.10`.
  The fixed `quick-xml` line requires 0.41 or newer, while the current
  Wayland scanner constraint remains `^0.39`.

---

## [0.36.1]

### Fixed

- **Aside tree panel width collapses on deep directories; header path not
  synced after aside click.**

  *Width / scroll (Issue 1):* The previous fix set a hard 200 px width on
  the aside column, which clips long paths in deeply-nested directories with
  no way to scroll horizontally. The outer column now uses
  `Length::FillPortion(1)` so the panel scales responsively with the window
  (gallery implicitly takes the remaining space). The tree widget is wrapped
  in a second `scrollable` with `Direction::Both` to add a horizontal
  scrollbar when paths overflow the panel width.

  *Header sync / gallery update (Issue 2):* After clicking a directory in
  the aside tree, `on_dir_changed` correctly started the cache pipeline and
  updated the gallery, but the header path input remained frozen at the
  previous directory because `DirNav` had no external setter.
  `DirNav::set_path` and `Header::set_path` were added; `on_dir_changed`
  now calls `self.header.set_path(…)` so the input stays in sync regardless
  of how navigation was triggered (header submit, file-picker, or aside click).

- **Explorer aside tree: focus current directory; no auto-close** (RFC 014 follow-up).
  Three UX corrections:

  *No auto-close on selection:* The pane stays open after the user picks a
  directory so they can navigate multiple subdirectories before closing manually.

  *Parent directories visible:* `DirectoryTree` is rooted at the filesystem
  root (`/` on Unix, `C:\\` on Windows). When the pane opens or navigation
  changes, the tree cascades `Toggled` events from root down to the current
  directory, revealing the full ancestor chain. `Aside` holds an `expand_queue`
  (outermost-first) drained one level per `Loaded` event.

  *Current directory selected and scrolled into view:* When the cascade
  completes (`ExpandDone`), `finish_expand` issues `Selected(target, Replace)`
  to highlight the current directory, then calls `widget::operation::snap_to`
  on a named outer `scrollable` (`aside-tree-scroll`) with `RelativeOffset::END`
  to scroll the viewport down to the selected row.

- **Explorer aside tree: always-visible panel replaced with toggle** (RFC 014).
  The previous always-on panel caused scroll/width problems (fixed width clipped
  deep paths; `Direction::Both` scrollbars were visually confusing). The panel
  is now toggled open/closed via a button left of the header path input
  (`icon_panel_left_open` / `icon_panel_left_close`). Selecting a directory in
  the tree closes the pane automatically. Gallery has full width by default.
  `Header::set_path` / `DirNav::set_path` keep the header input in sync after
  an aside-driven navigation.

- **Aside (directory tree) invisible on Explorer view** (v0.36.0 initial fix).
  `Aside::view()` used `column![tree].width(Length::Shrink)`, which collapses
  to zero width before the first async directory scan completes.
  Fixed by giving the column an explicit width; superseded above by the
  toggle approach.

---

## [0.36.0]

### Changed

- **ELOC splits** (RFC 013). Two files that exceeded the 500 ELOC threshold
  are split along natural logical seams; every `.rs` file is now under 300 ELOC.

  `app/src/core/update.rs` (543 ELOC) becomes a 35-ELOC router that delegates
  to three sub-files under `update/`: `cache.rs` (pipeline handlers and dir
  helpers), `component.rs` (Setup, Gallery, Header, Aside, Footer, and dialog
  delegation), and `ui.rs` (nav, toast, cursor, and dialog-close housekeeping).

  `crates/cache/tests/integration_tests.rs` (615 ELOC) becomes a 0-ELOC
  module doc, with tests split into four sibling files: `helpers.rs` (shared
  fixtures), `image.rs` (9 image-namespace tests), `video.rs` (7
  video-namespace tests), `cross.rs` (11 cross-namespace / session / parallel
  / directory tests). `crates/cache/Cargo.toml` gains `autotests = false`
  and four explicit `[[test]]` entries so `helpers.rs` is not compiled as a
  standalone binary.

### Fixed

- **Stale test assertions in `arama-ai`** (`video_similarity_config` tests).
  `test_1hour` asserted `len == 12` and `test_90s` checked all consecutive
  gaps ≥ 20 s, both written against an earlier algorithm that lacked
  `head_fixed_anchors_secs`. The current design intentionally keeps fixed
  head anchors (3 s, 9 s, 15 s) regardless of gap; the correct count for a
  1-hour video is 13. Tests rewritten to validate the design spec: fixed
  anchors are always present, and only non-fixed consecutive pairs must
  respect `min_sample_gap_secs`.
- **Dead-code and unused-import warnings** in `arama-cache` integration
  tests. Each sibling test binary (`image.rs`, `video.rs`, `cross.rs`)
  includes `helpers.rs` via `#[path]` but uses only a subset of its items.
  Added `#[allow(dead_code)]` on the `mod helpers` declaration in each
  binary; removed the unused `use std::path::Path` import from `cross.rs`.

---

## [0.35.0]

### Changed

- **Single-source workspace versioning + metadata inheritance** (RFC 012).
  The version now lives only in `[workspace.package].version`; every
  member inherits `version`, `authors`, `repository`, `license`,
  `edition`, `rust-version`, `categories`, and `keywords` via
  `{ workspace = true }`, keeping only its own `description` and `readme`.
  Internal crates in `workspace.dependencies` carry an explicit `version`
  alongside `path` so the full crate graph is publishable (required for
  deps.rs and docs.rs). `version.sh` updates both locations atomically.
- **Workspace `repository` corrected** from `.../orbok` to `.../arama`.
- **`version.sh` simplified** to a jq-free script that updates both
  `[workspace.package].version` and the internal `workspace.dependencies`
  version fields in a single command.
- **Release docs corrected** (`docs/src/dev/release.md`): release archives
  now use a no-parent-directory layout (project files at the archive
  root), and the version-bump step is the single `version.sh --update`
  command.

### Removed

- **Orphan crate `arama-storage`** (`crates/engine/storage`). The
  pre-`localcache` storage engine superseded by RFC 002 (v0.23.0). It had
  been outside the build graph — absent from `members`,
  `workspace.dependencies`, every dependency list, and `Cargo.lock`, with
  no source references — and is now deleted.

### Fixed

- **`pt2safetensors` 0.1.2 build break resolved** by upgrading to 0.1.3.
  0.1.2 declared `safetensors` with `default-features = false` but called
  `serialize_to_file` (gated behind `std` since safetensors 0.5.0), and
  resolved a different safetensors minor version (0.8) than `candle-core`
  0.10 (0.7), making the `View` trait incompatible across crate instances.
  0.1.3 pins `candle-core = "0.10"` and `safetensors = { version = "0.7",
  features = ["std"] }`; the workspace constraint is updated to `"0.1.3"`.
  See `rfcs/notes/dep-fix-pt2safetensors.md` for the full analysis.

- **Incorrect `readme` paths** in the `arama`, `arama-ai`, and
  `arama-ui-layout` manifests previously pointed at non-existent files;
  every member now resolves `readme` to the root `README.md`.

---

## [0.34.0]

### Added

- **Snora recipe: `Theme::custom` from design tokens** (`rfcs/notes/snora-recipe-theme-custom.md`). RFC-033 nine-section recipe documenting how to map a `Tokens` preset onto an iced `Theme::custom` so stock iced widgets track the active design preset. Covers the 6-role mapping, the expansion caveat, call-site patterns, and customization points. Intended as a contribution to the snora recipe collection; seeded from arama's implementation.
- **Smoke tests for `arama-i18n`** (`locale_round_trip`, `translation_and_fallback`).
  Cover locale switching, the current→English→raw-key fallback chain, and the
  `Locale` code/display-name accessors. The crate has zero heavyweight dependencies
  so the test binary is fast to build.
  `iced_test` was evaluated as a candidate for view-layer smoke tests but not
  adopted: its `Simulator` links the full iced rendering stack (wgpu, winit,
  wayland, tiny-skia) even for headless tests, making test builds prohibitively
  heavy with no proportionate benefit for a project whose testable logic lives
  outside the view layer.

### Changed

- **RFC 011 high-contrast caveat sharpened.** The explanation "iced 0.14 has no built-in high-contrast theme" replaced with the precise mechanism confirmed by the snora team: snora's 18-role `Palette` collapses to iced's 6-field `theme::Palette`, and iced's own palette-expansion algorithm cannot reproduce the hand-tuned HC values for the 12 roles that don't survive (`surface` variants, `*_text` on-colors, `border`, `focus`, `text_secondary/muted`). The "future RFC" framing corrected: a full-palette bridge is out of scope for snora by design; the future work is an arama-side `Theme::custom` task. Updated in RFC 011, the theme-setting handoff, and `docs/src/users/settings.md`.
- **`lucide-icons` 0.576.0 → 1.17.0.** The 20 removed icons are all
  brand/social-media icons (Twitter, GitHub, Figma, etc.); none are used
  in arama. The `iced` feature and all function signatures are unchanged.
  Workspace constraint updated to `"1"`. (Migration report:
  `rfcs/notes/dep-migration-lucide-icons.md`.)
- **`candle-core` / `candle-nn` / `candle-transformers` 0.9.2 → 0.10.2.**
  Zero items removed from any of the three crates. Every struct, trait,
  and function that arama-ai imports exists unchanged in 0.10.2. The two
  additions (`TokenizerFromGguf` in core, `remove_mean` in nn) are
  unrelated to arama's CLIP/wav2vec2 pipeline. Constraints in
  `arama-ai/Cargo.toml` updated to `"0.10"`. (Migration report:
  `rfcs/notes/dep-migration-candle.md`.)

---

## [0.33.0]

### Added

- **Application theme setting — light / dark / high-contrast** (RFC 011).
  A new Theme selector in Settings → General lets users choose among the
  four Snora Design presets. The choice is persisted in `settings.json`
  (`theme` field, `serde(default)` = light) and applied immediately with
  no restart.

  The switch moves three styling layers together: snora button tokens
  (and reserved container tokens) resolve from the active preset via
  `arama-theme`, and a new iced `.theme()` callback returns the matching
  base `Theme::Light` / `Theme::Dark` so the window background and all
  stock iced widgets track the preset. `arama-theme`'s global moved from
  a write-once `OnceLock` to a mutable `AtomicU8` (the same pattern as the
  i18n locale).

  High-contrast presets apply their full token set to arama's own
  controls; iced 0.14 has no built-in high-contrast base theme, so stock
  iced widgets fall back to the matching light/dark base — documented in
  the settings UI and as a named future RFC (a full `Tokens` →
  `Theme::custom` bridge).

  New `ThemePreset` enum lives in `arama-env` (pure data, GUI-free,
  alongside the other persisted setting enums); `arama-theme` maps it to
  tokens and the iced theme. Round-trip tests for the enum's discriminants
  and serde mapping added to `arama-env`.

### Changed

- **snora 0.25.0 → 0.25.1.** Additive re-export fix:
  `snora::design::contrast` now resolves through the facade. Drop-in; no
  source change required.

---

## [0.32.0]

### Changed

- **snora 0.18.1 → 0.25.0** (RFC 010). Drop-in for arama's existing usage —
  all `AppLayout` builder methods, `Toast`, `ToastIntent`, `ToastPosition`,
  `render`, `toast::subscription`, and `toast::sweep_expired` are unchanged.
  The one breaking change in the range (`Palette::roles()` made test-only in
  0.24.0) is not used by arama.

### Added

- **Adopt the Snora Design system for button styling** (RFC 010). snora
  0.25.0 ships an opt-in `design` feature: an iced-free, zero-dependency
  token crate (`snora-design`) plus an iced style bridge whose button
  colors are verified to meet WCAG AA contrast (≥4.5:1) across four
  built-in presets.

  - New `arama-theme` crate holds the active design tokens globally
    (the same pattern arama uses for i18n) and exposes drop-in button
    style functions (`primary`, `ghost`, `secondary`, `danger`) with
    iced's exact `fn(&Theme, button::Status) -> button::Style` shape.
  - arama's buttons migrate from iced's built-in styles to the
    token-driven equivalents: nav rail (active = primary, inactive =
    ghost), locale selector, cache-page stop button (danger), and
    setup skip button (secondary).
  - Initialised with `Tokens::light()` to match arama's default
    `Theme::Light`. A future light / dark / high-contrast setting can
    change only the initialisation, with no call-site churn.

  Migration analysis at `rfcs/notes/dep-migration-snora.md` (updated for
  the 0.18 → 0.25 range).

---

## [0.31.0]

### Changed

- **snora 0.8.0 → 0.18.0** (ten minor versions). Drop-in update —
  no source changes required. All `AppLayout` builder methods, `Toast`,
  `ToastIntent`, `ToastPosition`, `render`, `toast::subscription`, and
  `toast::sweep_expired` are present and signature-identical in 0.18.0.

  Notable changes across the skipped versions: `AppLayout` is marked
  `#[non_exhaustive]` (arama already used the builder, not struct
  literal); toast ordering fixed (newest toast now correctly appears
  closest to the anchor edge); `snora::keyboard::dismiss_on_escape`
  helper added (not yet used by arama); `Icon: PartialEq` added.

  Migration report at `rfcs/notes/dep-migration-snora.md`.

---

## [0.30.0]

### Changed

- **Replace custom `DirTree` with `iced-swdir-tree` 0.9.0** (RFC 009).
  The 455-line custom directory-tree widget in `crates/ui/widgets/src/dir_tree/`
  is removed and replaced by the `iced-swdir-tree` crate (same author; uses
  the same `iced 0.14`, `swdir 0.11`, and `lucide-icons 1` versions already
  in the workspace — no new transitive dependencies).

  Behaviour changes:
  - **Async scanning.** Expanding a directory no longer blocks the UI thread;
    it issues an async `iced::Task` that merges the result back when complete.
  - **`ensure_expanded` removed.** `iced-swdir-tree` natively shows all
    children on first expand, making the workaround added in v0.29.0 unnecessary.
  - **`Aside::new` simplified.** The `include_file` and `include_hidden`
    parameters are removed; `DirectoryFilter::FoldersOnly` encodes both.
  - **`Aside` is no longer `Clone`.** `DirectoryTree` holds an executor
    handle; the derive was unused.

---

## [0.29.0]

### Added

- **Gallery filename filter** (RFC 008). A search row above the
  thumbnail grid lets users filter visible files by filename substring
  (case-insensitive). The filter row shows a text input, a clear (✕)
  button, and a `N of M` count while filtering. Only matching files are
  shown; directory group labels are preserved as long as they have at
  least one matching entry. The filter resets automatically when the
  selected directory changes.

### Fixed

- **AI pipeline debug output removed** (RFC 008). Development
  `println!` calls annotated `// todo: delete debugger` have been
  removed from `video_extractor.rs`, `clip_encoder.rs`, and
  `video_similarity_pipeline.rs`. Frame extraction errors are now
  reported via `eprintln!` (prefixed `arama:`) rather than stdout.

- **Error handling sweep** (RFC 008).
  - `Setup::default()` failure is caught and surfaced as a startup
    error toast rather than panicking; the app falls back to a
    `Setup::fallback()` state that skips the wizard.
  - `set_extension_allowlist()` failure in `dir_node()` degrades
    gracefully to an unfiltered directory walk instead of panicking.
  - The thumbnail cache writer construction inside the async indexing
    task uses an early `return vec![]` instead of `.expect()`.
  - `SimilarPairsDialog` now checks for a `None` directory node and
    shows an error toast ("Select a directory first.") rather than
    unwrapping unconditionally.
  - Stale `// todo` placeholder comments removed from
    `media_focus_dialog/view.rs` and `similar_media.rs`.

---

## [0.28.0]

### Changed

- **i18n Phase 2 sweep** (RFC 007). All remaining hardcoded English
  strings translated to use `t()`. Six views covered:

  **Setup wizard** — "Download" / "Skip" buttons, "Not enough space"
  message, all three component names (CLIP, wav2vec2, ffmpeg),
  download-state labels (Missing, Downloading, Ready, Error), and the
  disk-space display.

  **Focus dialog** — "Cache lookup strategy" label, "Close" button.

  **Similar-pairs dialog** — "No valid pairs." empty state.

  **Header folder-picker** — "Folder" button label.

  **Gallery** — "No file to render." empty state.

- **Panic removed.** `state_name()` in the setup downloader no longer
  panics on an unrecognised AI model config; it falls back to the CLIP
  label and logs via `eprintln!`. Typo "donwload" corrected throughout.

- **Code comment language.** Japanese comments in `gallery/view.rs`
  translated to English (project convention).

---

## [0.27.0]

### Added

- **Stop button on Cache page ⏳ row.** While a caching run is active
  the in-progress row shows a ◉ stop button next to the "⏳ caching…"
  indicator. Pressing it aborts the active task via the existing
  `task_handle` and reloads the table.

- **Multilingual GUI — i18n foundation** (RFC 006). A new zero-dependency
  `arama-i18n` workspace crate (`crates/i18n/`) exposes `t(key)`,
  `set_locale(Locale)`, and `current_locale()`. The active locale is
  stored in a global `AtomicU8` — lock-free, callable from any thread.
  Fallback chain: current locale → English → raw key string, so
  partially-translated locales degrade gracefully.

  **English and Japanese** locale tables ship for the Settings page
  (all four tabs), the Cache page, and the side-nav tooltips.
  `Settings::locale: Locale` (serde default `En`) is persisted across
  restarts. A language selector (EN / 日本語 buttons) in Settings →
  General changes the locale immediately with no restart required.

  Phase 2 (gallery, focus dialog, similar-pairs dialog, setup wizard)
  is tracked in Unreleased.

---

## [0.26.0]

### Added

- **Configurable similarity threshold** (RFC 005). A labeled slider
  (range 0.50–1.00, step 0.01) in Settings → General replaces the
  hardcoded 0.86 constant that was marked `// todo ui sliders for
  these param(s): threshold` in the codebase. The value is persisted in
  `settings.json` with `serde(default)` so existing files continue to
  load. Both the focus-view filter (`MediaFocusDialog`) and the
  similarity-pairs finder (`SimilarPairsDialog`) now read the stored
  setting instead of the compile-time constant.

- **Working ffmpeg re-download** (RFC 005). The "Get" button in
  Settings → AI now downloads and unpacks the ffmpeg binary using the
  same GitHub CDN source as the first-run setup. Status is shown
  inline ("Downloading ffmpeg…", "ffmpeg is ready.", or an error
  message) using the same component pattern as the clip "Load" button.
  `VideoEngine::download_and_install()` async helper added to the
  sidecar crate.

---

## [0.25.0]

### Added

- **Cache control page** (RFC 004; external design in
  `docs/src/dev/design/`). A third side-nav page (🗃) with:

  A **per-directory table** of cached entries — directory path, file
  count (images + videos merged), total size, and the newest cached-at
  timestamp in absolute local time — sorted newest-first, with a
  case-insensitive path filter and a refresh button. The summary line
  always shows unfiltered totals.

  **Per-row clearing** (🗑) — removes that directory's database entries
  in both namespaces and deletes the generated thumbnail files.
  Non-recursive: each row is exactly one directory.

  An **add-directory form** — runs the existing indexing pipeline
  (thumbnails → embeddings) for an arbitrary directory without changing
  the Explorer's selection. The run is reflected in the table at start
  (⏳ row indicator, placeholder row for never-cached directories) and
  at finish (reload with final values). Explorer-initiated runs mark
  the table identically. The single-task rule is preserved: a new run
  aborts an in-flight one.

  Facade additions in `arama-cache`: `DirCacheSummary`,
  `summarize_by_dir()` on both readers (payload-free enumeration via
  `localcache::EntryInfo`), and `delete_in_dir()` on both writers.
  Four new spec tests cover grouping/aggregation, the empty cache,
  thumbnail deletion, and non-recursiveness. New workspace dependency:
  `chrono` (clock feature only) for local-time formatting.

---

## [0.24.0]

### Changed

- **Side-nav shell** (RFC 003).
  The header-mounted settings button and the collapsible aside rail are
  replaced by a snora `side_bar` nav rail with two icon buttons:

  **Explorer** (`📁`) — the default page. Renders the directory-input
  header (full width), the always-visible directory tree as the left
  tile, and the gallery as the right tile. `AppLayout.header` is no
  longer used; the header widget lives inside the Explorer page body so
  that it is absent when another page is active.

  **Settings** (`⚙`) — renders the full settings content (General,
  AI, File system, About tabs) directly in the body without a modal.
  Settings state (active tab, AI loading message) is preserved across
  page switches because the widget is a persistent field on `App` rather
  than a dynamically created dialog.

  The `Aside` open/close toggle is removed; the directory tree is always
  visible. The `Dialog::SettingsDialog` variant is removed from the
  dialog enum. `NavTo(NavPage)` is the new message for page switching.
  No new dependencies are required — the nav rail is built from the
  existing Lucide icon set and iced button primitives.

---

## [0.23.0]

### Added

- **Directory switch cancels indexing** — switching the active directory
  while thumbnail or embedding generation is in progress now aborts the
  running task immediately (via `Task::abortable` + per-file
  `yield_now`), then starts a fresh run for the new directory. Previously
  the switch was silently ignored until indexing finished.

### Changed

- **Cache engine replaced with `localcache` v0.20** (RFC 002).
  The in-house `file-feature-cache` engine is retired. `arama-cache`
  now uses `localcache` for all storage: one SQLite file, two namespaces
  (`image` / `video`), `MetadataThenFullHash` change detection, parallel
  reads via `ReadPool`, and v1 → v2 one-time migration on first launch.
  Thumbnail files are renamed from row-id–based to path-hash–based
  (`blake3(canonical_path)[..16].jpg`). Public API of `arama-cache` is
  unchanged; all consumers compile without modification.

- **ffmpeg download source** — Linux and Windows now download ffmpeg
  from `yt-dlp/FFmpeg-Builds` on GitHub CDN instead of
  `johnvansickle.com` (Linux) and `gyan.dev` (Windows). Both were
  personal servers with low throughput; GitHub CDN matches the speed of
  the HuggingFace model downloads. `ffmpeg-sidecar` is removed from the
  dependency tree entirely; extraction is now handled directly using
  `tar`/`xz2` (Linux) and `zip` (macOS / Windows).

- **Setup download throughput** — progress updates in the download
  stream were sent with `.await` on every HTTP chunk, stalling the
  transfer whenever the iced event loop was busy (most visible with
  ffmpeg on slow-chunk hosts). Changed to `try_send` (non-blocking,
  drops update when channel is full) and increased `BufWriter` capacity
  from 8 KB to 256 KB.

- **Release archive structure** — archives are now named and structured
  as `arama-vX.Y.Z.tar.gz` with a matching `arama-vX.Y.Z/` inner
  directory. Previously the inner directory retained the source folder
  name (`arama-0.21.0/`) regardless of the release version.

### Fixed

- **`SQLITE_CANTOPEN (14)` on first run** — `localcache` / SQLite does
  not create intermediate directories. The `.arama-cache/` directory is
  now created with `create_dir_all` before any engine or pool is opened.

- **`all_in_dir` / `all_in_dir_and_sub_dirs` with a file path** — the
  "find similar" dialog passes the currently focused media file's path to
  these queries. `localcache`'s `path_in_dir` expects a directory;
  passing a file path returned zero entries and caused an index-out-of-
  bounds panic. Both readers now resolve a file path to its parent
  directory automatically (`dir_of` helper).

- **`similar_pairs_dialog` panic on missing features** — `.expect` on
  `features` panicked when a cache entry existed (thumbnail generated)
  but embeddings had not yet been computed. Changed to `Option` chaining;
  such entries are silently skipped.

- **Settings button on header had no effect** — `SettingsNav` fired
  `Message::SettingsOpen` but `header/update.rs` returned `Task::none()`
  instead of propagating it as `Header::Event::SettingsOpen`. The app's
  handler (which opens the settings dialog) was never reached.

---

## [0.22.0]

### Changed

- **UI framework migrated to snora v0.8** (RFC 001).
  The hand-rolled iced `stack!` + `overlay` layout is replaced by
  `snora::AppLayout`. Dialogs (`MediaFocusDialog`, `SimilarPairsDialog`,
  `SettingsDialog`) are now presented via `snora::Dialog`. Context-menu
  backdrop and click-outside dismissal are handled by snora. Error
  notifications use the snora toast system (`ToastIntent::Error`,
  `ToastPosition::BottomEnd`) — the previous `eprintln!` placeholders are
  replaced with visible toasts. Header and footer heights are owned by
  their respective components.
