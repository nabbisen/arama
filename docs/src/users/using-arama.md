# Using arama

## The Explorer page

The Explorer page is the default view after setup. It has three
areas:

```
┌──────────────────────────────────────────────────────────┐
│  📁  │  [ directory path input ]       [ ⊞ pairs ]      │
│  🗃  ├────────────────┬─────────────────────────────────┤
│  ⚙   │  Directory     │  Gallery                        │
│      │  tree          │  ┌──┐ ┌──┐ ┌──┐                │
│      │                │  │  │ │  │ │  │                │
│      │                │  └──┘ └──┘ └──┘                │
│      │                │                                 │
├──────┴────────────────┴─────────────────────────────────┤
│  [ image path ]          [ slider ]   42 files (3 dirs) │
└──────────────────────────────────────────────────────────┘
```

**Side nav** (far left) — three destinations, each icon with its name
shown beneath it:
- 📁 Explorer (current page)
- 🗃 Cache
- ⚙ Settings

**Header bar** — directory path input and the **Similarity pairs**
button, labelled beside its icon rather than shown only on hover. It
stays disabled until embedding has completed for the directory (see
"Selecting a directory" below); while disabled, a line beside it reads
"Available when indexing finishes" so the reason is never only a
colour change.

**Directory tree** (left panel) — shows the folder hierarchy. Click
any folder to select it and start indexing its contents.

**Gallery** (right panel) — displays thumbnails for all indexed files
in the selected directory. Thumbnail size is controlled by the slider
in the footer.

**Footer** — shows the hovered file path, a thumbnail-size slider
(128 – 384 px), and file/directory counts.

## Selecting a directory

Click any folder in the directory tree. arama immediately:

1. Loads the directory structure.
2. Starts a background indexing pass: generates thumbnails for any
   file not yet cached, then computes CLIP embeddings (and, for video,
   an audio acoustic-texture feature derived from the wav2vec2 model)
   for files that don't have them yet.

The spinning indicators on folder icons in the tree show that indexing
is in progress. The Similarity Pairs button stays disabled until
embedding has actually *completed* for the directory — not merely
started, and not merely because the directory has more than one
thumbnail. Stopping partway through (below) leaves the button disabled,
even though some files were already cached: a partially-indexed
directory never presents itself as fully indexed.

**Switching directories mid-index** starts a fresh pass for the new
selection and cancels the previous one — both the thumbnail phase and
the embedding phase, not only embedding. A small batch of image files
already dispatched may finish in the background after the switch (its
results are simply cached for later use, and it does not block or
interfere with the new directory), but no further batches start; ffmpeg
reading a video file when the switch happens is stopped at once. If
arama is already analysing that video, the analysis finishes first.
Either way the video is indexed again rather than counted as failed.

## Browsing the gallery

The gallery shows thumbnails for every file in the selected directory
(subdirectory depth is controlled in Settings). Hover over a thumbnail
to see its full path in the footer.

Use the **thumbnail size slider** in the footer to zoom in or out
(range: 128 – 384 px).

Type in the **filter box** at the top of the gallery to narrow the
display to files whose filename contains the typed text
(case-insensitive). A `N of M` count shows how many files match. Press
✕ or clear the box to show all files again. The filter resets when you
select a different directory.

Right-clicking a thumbnail opens a **context menu** with:
- Open file
- Show in folder
- Move to trash

## Finding similar media (focus view)

Click any thumbnail to open the **focus view** for that file. The focus
view shows files sorted by similarity to the selected item, highest
first, filtered to those above the similarity threshold (0.86 by
default).

The scope of the search is set using the **Cache lookup strategy**
pick list in the focus view:
- **Everywhere** — all indexed files across the directory tree
- **Current directory and subdirectories** — files under the same
  parent folder and below
- **Current directory only** — files in the same immediate folder

Navigate the focus view history with the back/forward controls.

## Similarity Pairs

Click the **⊞** button in the header to open the **Similarity Pairs**
dialog. This scans every pair of indexed files and surfaces those
whose similarity exceeds the threshold, grouped by score. Use this
to find near-duplicate images or videos across a large library.

The scan runs asynchronously and does not block the rest of the
interface; results appear all at once when the full scan completes, not
progressively.

## Using arama with the keyboard

Every part of arama can be reached and used without a mouse.

**Tab** and **Shift+Tab** move between the controls on the current
page, one at a time. **F6** and **Shift+F6** jump straight to the next
or previous panel instead - useful for skipping from the side nav to
the gallery, or from the directory tree to the header, without
stepping through everything in between.

The **folder tree**, the **gallery**, the **Similarity Pairs** list,
and the **focus view**'s media strip are each a single stop along that
path, not one stop per item. Once Tab or F6 has reached one of them,
the **arrow keys** move within it:

- **Directory tree** — Up/Down move between rows; Left/Right
  collapse/expand a folder; Home/End jump to the first/last row.
- **Gallery** — the arrows move across and down the grid; Home/End
  jump to the first/last file.
- **Similarity Pairs** — Up/Down move between pairs.
- **Focus view's media strip** — Left/Right move between the
  similar items shown beside the selected file.

**Enter** or **Space** opens whichever row or thumbnail the arrows
last left you on - the same as clicking it. Afterward, focus stays on
the control that was just used, so the next Tab continues from there
rather than starting over.

**Shift+F10**, or the dedicated **Menu** key, opens the gallery's
context menu on the current thumbnail - the same menu a right click
already opens.
