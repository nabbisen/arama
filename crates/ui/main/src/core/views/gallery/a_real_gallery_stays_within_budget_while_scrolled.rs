//! T110 (review 209 round 5's R24, required: "a headless test - a
//! 2,000-item gallery in `Simulator`, scrolled top to bottom in steps
//! via a scrollable operation, running decode tasks at each step; at
//! every step `total_bytes()` stays within budget and every in-view
//! cell has actually been requested; this must be repeatable in CI,
//! not a one-off manual run").
//!
//! The round 5 evidence this replaces measured peak resident memory
//! with 64x64 JPEG fixtures that never got scrolled at all - R24 found
//! three problems with that: tiny fixtures don't exercise real decode
//! cost, AI-model memory swamped the signal, and nothing was ever
//! scrolled, so `PreviewStore`'s own eviction was never exercised. This
//! test fixes the third problem directly and permanently, in CI, with
//! no AI models and no manual measurement at all: 2,000 distinct
//! decode identities (each its own copy of one real, decodable PNG, so
//! the *file* is cheap to create but each gets its own `PreviewStore`
//! entry), a thumbnail size large enough that fewer than half of them
//! can be held in budget at once, and eleven real `scrollable::snap_to`
//! operations driving a real `UserInterface` from top to bottom - the
//! same technique `a_filter_change_reuses_a_tree_position_for_a_
//! different_file.rs`'s own "key test" uses, extended with a real
//! scroll instead of a filter change.
//!
//! Asserting `total_bytes() <= budget` at every step (not only the
//! last) and that every strictly-in-view path has an entry (`is_
//! requested`) at every step is the CI-repeatable form of "the budget
//! holds under real scrolling, and nothing on screen is ever left
//! blank" - no real window, no manual run, no AI models.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use iced_test::core::renderer::Headless;
use iced_test::core::widget::operation::scrollable::{snap_to, RelativeOffset};
use iced_test::core::{Font, clipboard, mouse, time, window};
use iced_test::runtime::{UserInterface, user_interface};

use super::message::Message;
use super::{Gallery, GALLERY_PREVIEW_BUDGET_BYTES};
use crate::test_support::run_task_for_test;

type Renderer = iced_test::renderer::Renderer;

/// 2,000 (round 5's own scale for this question, R24) distinct decode
/// identities.
const ITEM_COUNT: usize = 2_000;
/// Large enough, against one real 256x256 source icon (`Fit::Cover`
/// scales down, never up), that `256 MiB / (250 * 250 * 4 bytes)` is
/// about 1,125 entries - comfortably fewer than `ITEM_COUNT`, so
/// scrolling past all 2,000 genuinely forces eviction, not just a
/// one-time fill.
const THUMBNAIL_SIZE: u16 = 250;
const SCALE: f32 = 1.0;
const WINDOW: iced::Size = iced::Size::new(1000.0, 700.0);
/// Top (0.0) to bottom (1.0) in steps small enough that consecutive
/// steps' viewports overlap (a sweep, not a series of jumps that skip
/// most of the 2,000 rows) - large enough a number that this actually
/// forces real eviction once the budget fills, not just a one-time
/// climb that never reaches it.
const SCROLL_STEPS: usize = 50;

fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

/// A directory, outside this repository's own worktree, that cleans
/// itself up on drop (even on a failed assertion) - this test's own
/// disposable library of 2,000 fixture paths. `std::env::temp_dir()`,
/// not a path under this crate's own `CARGO_MANIFEST_DIR`, so a CI
/// runner's own temp cleanup (not this repository's) owns it.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new() -> Self {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("the system clock is after 1970")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "arama-t110-r24-gallery-scroll-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create this test's own scratch directory");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `ITEM_COUNT` distinct file names, each a copy of the one real 256x256
/// icon already in this repository (cheap enough to create - about 48
/// KiB each, under 100 MiB total - and still a real, independently
/// decodable file at each of its own paths - a `PreviewStore` entry is
/// keyed by path, not by content, so this gives 2,000 genuinely distinct
/// decode identities without hand-authoring 2,000 real images).
///
/// A copy, not a symlink: `std::os::unix::fs::symlink` doesn't exist on
/// Windows, which arama supports (review 209 round 6, R26), and a
/// cross-platform `std::fs::hard_link` would still fail if the scratch
/// directory (`std::env::temp_dir()`) and this repository's checkout
/// ever land on different filesystems/volumes, which a copy never does.
fn big_gallery(scratch: &Path) -> Gallery {
    let real_icon = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../packaging/icons/hicolor/256x256/io.github.nabbisen.arama.png"
    );

    let mut inner = BTreeMap::new();
    for i in 0..ITEM_COUNT {
        let name = format!("item-{i:05}.png");
        let copy = scratch.join(&name);
        std::fs::copy(real_icon, &copy).expect("create this test's own copied fixture file");
        inner.insert(name, copy.to_string_lossy().into_owned());
    }
    let mut outer = BTreeMap::new();
    outer.insert(scratch.to_path_buf(), inner);

    let mut gallery = Gallery::new();
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, SCALE);
    gallery
}

/// Dispatches one real `RedrawRequested` through the real tree and
/// returns every `Message` it alone produced - same as the key test's
/// own `redraw_and_collect`.
fn redraw_and_collect(
    renderer: &mut Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Vec<Message> {
    let mut messages = Vec::new();
    let _ = raw.update(
        &[iced_test::core::Event::Window(window::Event::RedrawRequested(
            time::Instant::now(),
        ))],
        mouse::Cursor::Unavailable,
        renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    messages
}

/// Feeds `message` through `gallery.update`, then runs whatever `Task`
/// it returns to completion and feeds every message that produces back
/// in too - draining to a fixed point, not just one level deep, so a
/// `CellInView` that starts a decode `Task` ends with that decode's own
/// `PreviewResult` actually applied (`apply_result`), the real pixels
/// actually counted in `total_bytes()`, not left at `Loading` forever.
fn apply_and_drain(gallery: &mut Gallery, message: Message) {
    let mut pending = vec![message];
    while let Some(message) = pending.pop() {
        let task = gallery.update(message);
        pending.extend(run_task_for_test(task));
    }
}

#[test]
fn a_real_gallery_of_2000_cells_stays_within_budget_and_requests_every_in_view_cell_while_scrolled()
 {
    let scratch = ScratchDir::new();
    let mut gallery = big_gallery(scratch.path());

    let mut renderer = headless_renderer();
    let mut cache = user_interface::Cache::default();
    let mut peak_bytes = 0u64;

    for step in 0..=SCROLL_STEPS {
        let fraction = step as f32 / SCROLL_STEPS as f32;

        let element = gallery.view(THUMBNAIL_SIZE, SCALE);
        let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);

        // A real scrollable operation - not a hand-picked visible
        // range - moves the real viewport before the redraw below
        // measures what is actually on screen at this new position.
        let mut operation = snap_to::<()>(
            iced::widget::Id::from(Gallery::SCROLLABLE_ID),
            RelativeOffset {
                x: Some(0.0),
                y: Some(fraction),
            },
        );
        raw.operate(&renderer, &mut operation);

        let messages = redraw_and_collect(&mut renderer, &mut raw);
        cache = raw.into_cache();

        for message in messages {
            apply_and_drain(&mut gallery, message);
        }

        let total_bytes = gallery.preview_store.total_bytes();
        peak_bytes = peak_bytes.max(total_bytes);
        assert!(
            total_bytes <= GALLERY_PREVIEW_BUDGET_BYTES,
            "step {step} (scroll fraction {fraction}): total_bytes ({total_bytes}) must stay \
             within the gallery's own budget ({GALLERY_PREVIEW_BUDGET_BYTES})"
        );

        let in_view = gallery.visibility.in_view();
        assert!(
            !in_view.is_empty(),
            "step {step} (scroll fraction {fraction}): a real scroll to this position must \
             bring at least one cell into view, or this step is not testing anything"
        );
        for path in &in_view {
            assert!(
                gallery.preview_store.is_requested(path),
                "step {step} (scroll fraction {fraction}): {path:?} reads as in view but was \
                 never requested - it would draw blank"
            );
        }
    }

    eprintln!(
        "=== 2,000-cell scroll sweep: peak total_bytes={peak_bytes} (budget \
         {GALLERY_PREVIEW_BUDGET_BYTES}) over {} steps ===",
        SCROLL_STEPS + 1
    );
    // R24's own complaint about the evidence this replaces: nothing was
    // ever scrolled, so eviction was never exercised. A sweep that
    // never gets close to the budget would make the assertions above
    // vacuous in the same way - this fails loudly instead, so a future
    // change to the fixture, the budget or the thumbnail size that
    // quietly stops exercising eviction is caught here, not assumed.
    assert!(
        peak_bytes >= GALLERY_PREVIEW_BUDGET_BYTES * 9 / 10,
        "the budget ({GALLERY_PREVIEW_BUDGET_BYTES}) was never seriously approached (peak was \
         only {peak_bytes}) - this sweep is not exercising real eviction pressure, which is the \
         whole point of this test"
    );
}
