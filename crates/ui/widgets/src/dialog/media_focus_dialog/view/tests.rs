//! T102 §6.11: the media-focus dialog's current strip-item wrapper
//! (`view.rs`'s `cell` for `self.current_strip_index == Some(index)`,
//! `snora::design::control(...).id(CURRENT_STRIP_ITEM_ID).mark_alone()
//! .padding(0)`) must keep its content's size identical to a plain
//! neighbour's - the same property already proven for the gallery's
//! own current cell (`arama-ui-main`'s `gallery/view/tests.rs`) and the
//! *Similar pairs* dialog's own current row
//! (`similar_pairs_dialog/view/tests.rs`), the third and now fourth of
//! the four `mark_alone` wrappers §6.11 names.
//!
//! Real widget tree, traced by hand against `view.rs`'s own source
//! (confirmed against the actual child counts measured below, the same
//! way `similar_pairs_dialog/view/tests.rs`'s own equivalent test was
//! traced - not assumed):
//!
//! ```text
//! column![main_media, view_control, similar_media, footer]   (root, 4)
//!   similar_media = column![status, body, footer]            (root.child(2), 3)
//!     body = mouse_area(scrollable(container(items_row)))    (similar_media.child(1))
//!       - `mouse_area` adds no layout node of its own (the same
//!         "transparent" property `similar_pairs_dialog/view/tests.rs`'s
//!         own `pairs_columns` trace already relies on) - `body`'s own
//!         layout node IS the scrollable's.
//!       - `body.child(0)` is the scrollable's content: the `container`
//!         around `items_row` - unlike `mouse_area`, `container` is a
//!         real layout node with exactly one child.
//!       - `body.child(0).child(0)` is `items_row` itself (the `Row`).
//!         items_row.child(index) = `column![cell, similarity_badge]`
//!         per similar-media item (2 children each).
//!         items_row.child(index).child(0) = `cell` - the `control`-
//!         wrapped current item at `index == current_strip_index`,
//!         a plain `item` (mouse_area-wrapped image) everywhere else.
//! ```
//!
//! No real thumbnail file is needed here: every bound in this test
//! comes from `Widget::layout`, never `Widget::draw` (no redraw/update
//! pass runs) - `similar_pairs_dialog/view/tests.rs`'s own equivalent
//! test already establishes that layout alone never decodes an image,
//! only drawing does (`gallery_current_item_scroll.rs`'s stricter
//! "must be a real, decodable file" rule is for a harness that *does*
//! redraw).

use iced::Size;
use iced_test::core::layout::Limits;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Tree;
use iced_test::core::{Font, Layout};
use std::sync::Mutex;

use arama_env::cache_lookup_strategy::CacheLookupStrategy;

use super::super::MediaFocusDialog;
use super::super::message::Message;
use super::super::types::SimilarMediaItem;
use crate::dialog::similarity_read_outcome::SimilarityReadOutcome;

/// `arama_theme::set_text_scale` is a process-global atomic, same
/// reasoning as `similar_pairs_dialog/view/tests.rs`'s own
/// `TEXT_SCALE_TEST_LOCK` - a second, independent lock rather than a
/// cross-module dependency on that one (private to its own module).
static TEXT_SCALE_TEST_LOCK: Mutex<()> = Mutex::new(());

type Renderer = iced_test::renderer::Renderer;

fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

fn item(path: &str, similarity: f32) -> SimilarMediaItem {
    SimilarMediaItem {
        path: path.to_string(),
        thumbnail_path: None,
        similarity,
    }
}

/// Five fake items (not real files - this test never draws, only lays
/// out, see the module doc above), fed through the real
/// `Message::SimilarMediaReady` path so `current_strip_index` ends up
/// `Some(0)` the same production way `update.rs` sets it, not by
/// reaching into a private field directly.
fn dialog_with_a_similar_media_strip() -> MediaFocusDialog {
    let mut dialog = MediaFocusDialog::new(
        std::path::PathBuf::from("/nonexistent-t102-fixture.png"),
        CacheLookupStrategy::default(),
        0.5,
        None,
    );
    let items = (0..5)
        .map(|i| item(&format!("/fixture/t102-strip-{i}.jpg"), 0.9))
        .collect();
    let _ = dialog.update(
        Message::SimilarMediaReady(SimilarityReadOutcome {
            items,
            had_errors: false,
            nothing_indexed: false,
            ffmpeg_missing_with_videos: false,
        }),
        1.0,
    );
    assert_eq!(
        dialog.current_strip_item_path(),
        Some(std::path::PathBuf::from("/fixture/t102-strip-0.jpg")),
        "this fixture's own premise: the strip's first item must be current, or this test is \
         not exercising current-vs-neighbour at all"
    );
    dialog
}

#[test]
fn current_strip_item_keeps_its_content_size_at_100_percent_and_at_larger() {
    let _guard = TEXT_SCALE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let dialog = dialog_with_a_similar_media_strip();
    let window_width = 1200.0_f32;

    for (label, scale) in [
        ("100%", arama_env::TextScale::Default),
        ("Larger", arama_env::TextScale::Larger),
    ] {
        arama_theme::set_text_scale(scale);
        // A fresh renderer per iteration, not one reused across both -
        // `iced_tiny_skia`'s own raster cache panics ("Image should be
        // allocated", `raster.rs:146`) the *second* time the same
        // nonexistent path is measured through one renderer (every
        // thumbnail here is a fake fixture path - see the module doc
        // on why that is safe for a pure `layout()` call). Found by
        // reproducing it directly on this test and on the already-
        // committed `similar_pairs_dialog` sibling test, which shares
        // the same shape and the same bug, fixed there too.
        let renderer = headless_renderer();
        let mut element: iced::Element<'_, Message> = dialog.view();
        let mut tree = Tree::new(element.as_widget());
        let limits = Limits::new(Size::ZERO, Size::new(window_width, 2000.0));
        let node = element
            .as_widget_mut()
            .layout(&mut tree, &renderer, &limits);
        let root = Layout::new(&node);

        eprintln!(
            "=== T102 §6.11 {label}: root.children()={} ===",
            root.children().count()
        );
        let similar_media = root.child(2);
        eprintln!(
            "=== T102 §6.11 {label}: similar_media.children()={} ===",
            similar_media.children().count()
        );
        let body = similar_media.child(1);
        eprintln!(
            "=== T102 §6.11 {label}: body(mouse_area->scrollable).children()={} ===",
            body.children().count()
        );
        let scrollable_content = body.child(0); // the container around items_row
        eprintln!(
            "=== T102 §6.11 {label}: scrollable_content(container).children()={} ===",
            scrollable_content.children().count()
        );
        let items_row = scrollable_content.child(0);
        eprintln!(
            "=== T102 §6.11 {label}: items_row(Row).children()={} ===",
            items_row.children().count()
        );
        let current_item_wrapper = items_row.child(0); // index 0: current
        let neighbour_item_wrapper = items_row.child(1); // index 1: a plain neighbour
        let current_cell = current_item_wrapper.child(0);
        let neighbour_cell = neighbour_item_wrapper.child(0);
        let current_bounds = current_cell.bounds();
        let neighbour_bounds = neighbour_cell.bounds();
        eprintln!(
            "=== T102 §6.11 {label}: current cell bounds={current_bounds:?}, neighbour cell \
             bounds={neighbour_bounds:?} ==="
        );
        assert_eq!(
            current_bounds.width, neighbour_bounds.width,
            "at {label}, the current strip item's own `control` wrapper (mark_alone, padding \
             0) must keep its content's width identical to a plain neighbour's - \
             current={current_bounds:?}, neighbour={neighbour_bounds:?}"
        );
        assert_eq!(
            current_bounds.height, neighbour_bounds.height,
            "at {label}, the current strip item's own `control` wrapper must keep its \
             content's height identical to a plain neighbour's - current={current_bounds:?}, \
             neighbour={neighbour_bounds:?}"
        );
    }

    arama_theme::set_text_scale(arama_env::TextScale::default());
}
