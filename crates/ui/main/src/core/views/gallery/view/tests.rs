//! T087 rework (review 202 R1): the real agreement test review 202
//! asks for, replacing/extending the circular one in
//! `geometry/tests.rs` ("today's geometry tests compare `grid_geometry`
//! with a copy of its own formula, which cannot fail for the right
//! reason"). This one is **not** a second call to [`visual_rows`]
//! compared against itself - it renders a populated, two-folder
//! gallery through iced's own real layout engine (the same technique
//! `app/src/core/tests/tab_stop_inventory.rs` already uses for
//! `Operation`s), reads each drawn row's actual cell count from the
//! laid-out tree, and asserts that against calling [`visual_rows`]
//! independently - two different code paths (iced's real layout engine
//! driving the production `view()`, versus the pure row-model function)
//! that can only agree if `columns_in_rows` really draws from the same
//! model `move_current` moves through.
//!
//! Folder A (5 files) + folder B (4 files) is R1's own worked example:
//! at 4 columns, A's last row has only 1 item, so a folder boundary
//! falls mid-row - exactly the shape a flat chunking (the bug this
//! rework fixes) would get wrong.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use iced_test::core::layout::Limits;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Tree;
use iced_test::core::{Font, Layout, Size};

use super::super::geometry::{grid_geometry, visual_rows};
use super::super::message::Message;
use super::super::{Gallery, SPACING};

/// `arama_theme::set_text_scale` is a process-global atomic
/// (`crates/theme/src/lib.rs`) - this crate's tests have not touched
/// it before `current_cell_keeps_its_content_size_test` below, which is
/// the first in this test binary to; guarded the same way
/// `crates/theme/src/tests.rs`'s own `THEME_TEST_LOCK` guards it there,
/// so a future test elsewhere in this binary that also reads
/// `arama_theme::tokens()` cannot race it.
static TEXT_SCALE_TEST_LOCK: Mutex<()> = Mutex::new(());

type Renderer = iced_test::renderer::Renderer;

/// The backend comes from `ICED_TEST_BACKEND` (`.cargo/config.toml`: tiny-skia),
/// as in `app/src/core/tests/tab_stop_inventory.rs`. With `None`, iced tries
/// wgpu first, so a machine with a GPU and a CI runner without one would run
/// this test on two different renderers.
fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

/// A real, decodable thumbnail for every cell. The cells' size does not
/// depend on it (`ImageCell` is sized by `thumbnail_size`), but a path that
/// does not exist cannot be used: tiny-skia 0.14's image cache records a
/// failed load and panics the next time the same image is measured
/// (`iced_tiny_skia-0.14.0/src/raster.rs`, "Image should be allocated"),
/// and this test lays the gallery out many times with one renderer.
fn thumbnail() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../packaging/icons/hicolor/32x32/io.github.nabbisen.arama.png"
    )
    .to_owned()
}

/// Folder A: 5 files (`a0`..`a4`), folder B: 4 files (`b0`..`b3`) - R1's
/// own worked example (a short last row in the first folder).
fn two_folder_gallery() -> Gallery {
    let dir_a = PathBuf::from("/fixture/dirA");
    let mut inner_a = BTreeMap::new();
    for i in 0..5 {
        inner_a.insert(format!("a{i}"), thumbnail());
    }
    let dir_b = PathBuf::from("/fixture/dirB");
    let mut inner_b = BTreeMap::new();
    for i in 0..4 {
        inner_b.insert(format!("b{i}"), thumbnail());
    }

    let mut outer = BTreeMap::new();
    outer.insert(dir_a, inner_a);
    outer.insert(dir_b, inner_b);

    let mut gallery = Gallery::new();
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, 100, 1.0);
    gallery
}

/// Walks down from the root layout to `columns_in_rows`' own output
/// node, through the exact wrapper chain `Gallery::view` builds:
/// `column![filter_row, content]` (root) -> `content`'s `mouse_area`
/// (transparent - returns its inner node verbatim, no `Node` of its
/// own: `iced_widget-0.14.2/src/mouse_area.rs`'s `layout`) -> the
/// `scrollable` -> the centering `container` (`.center_x(Fill)
/// .center_y(Fill)`) -> review 203 R7's ring-room `container`
/// (`.padding(ring_reach)`, wrapping the grid so an edge cell's focus
/// ring has somewhere to go) -> the `GRID_WIDTH_SENSOR_ID` `container`
/// -> `Responsive` -> the `column(content)` `columns_in_rows` builds.
fn grid_rows_node(root: Layout<'_>) -> Layout<'_> {
    root.child(1) // content: mouse_area (transparent) -> scrollable
        .child(0) // the centering container
        .child(0) // review 203 R7's ring-room container
        .child(0) // the `GRID_WIDTH_SENSOR_ID` container
        .child(0) // `Responsive`
        .child(0) // `columns_in_rows`' own `column(content)`
}

/// The width `GRID_WIDTH_SENSOR_ID` was measured at - the exact value
/// `find_focused_collection` (`app/src/core/update/keyboard.rs`) reads,
/// by the same id, for the real arrow-key math. One `.child(0)` deeper
/// than the centering container since review 203 R7's ring-room
/// container (see `grid_rows_node` above) now sits between them.
fn grid_width(root: Layout<'_>) -> f32 {
    root.child(1).child(0).child(0).child(0).bounds().width
}

/// Every row `columns_in_rows` actually drew, as its cell count - the
/// folder-heading `text()` leaves between a folder's own rows have no
/// children at all (`Text` is a leaf), while a row of cells always has
/// at least one, so filtering on that tells one from the other without
/// needing any id on a per-cell basis (handoff §10: never one).
fn rendered_row_lengths(root: Layout<'_>) -> Vec<usize> {
    grid_rows_node(root)
        .children()
        .filter(|child| child.children().len() > 0)
        .map(|row| row.children().len())
        .collect()
}

/// Renders `gallery` at `thumbnail_size` inside a window `window_width`
/// wide (and generously tall, so nothing here depends on vertical
/// scrolling), through iced's own layout engine - no part of this
/// reads `visual_rows` or `grid_geometry`.
fn render(
    gallery: &Gallery,
    thumbnail_size: u16,
    window_width: f32,
    renderer: &Renderer,
) -> (Vec<usize>, f32) {
    let mut element: iced::Element<'_, Message> = gallery.view(thumbnail_size, 1.0);
    let mut tree = Tree::new(element.as_widget());
    let limits = Limits::new(Size::ZERO, Size::new(window_width, 4000.0));
    let node = element.as_widget_mut().layout(&mut tree, renderer, &limits);
    let root = Layout::new(&node);
    (rendered_row_lengths(root), grid_width(root))
}

/// Review 202 R1's own requirement: "render a populated, two-folder
/// gallery headlessly at several widths and slider steps, read each
/// row's items from the laid-out tree, and assert they equal the row
/// model the arrows use."
#[test]
fn drawn_rows_agree_with_the_row_model_the_arrows_move_through() {
    let renderer = headless_renderer();
    let gallery = two_folder_gallery();
    let dirs: Vec<&PathBuf> = gallery
        .visible_entries()
        .iter()
        .map(|(dir, _, _)| *dir)
        .collect();

    for &window_width in &[260.0_f32, 460.0, 620.0, 900.0, 1400.0] {
        for &thumbnail_size in &[
            arama_env::MIN_THUMBNAIL_SIZE,
            224,
            arama_env::MAX_THUMBNAIL_SIZE,
        ] {
            let (actual_lengths, measured_grid_width) =
                render(&gallery, thumbnail_size, window_width, &renderer);

            let geometry = grid_geometry(measured_grid_width, thumbnail_size, SPACING);
            let expected_lengths: Vec<usize> = visual_rows(&dirs, geometry.columns)
                .iter()
                .map(Vec::len)
                .collect();

            assert_eq!(
                actual_lengths, expected_lengths,
                "window {window_width}px, thumbnail {thumbnail_size}px (measured grid \
                 width {measured_grid_width}px, {} columns): the rendered row shape must \
                 equal visual_rows' own row model",
                geometry.columns,
            );
        }
    }
}

/// Handoff T102 §6.11: the current cell's own wrapper
/// (`snora::design::control(..).mark_alone().padding(0)`, `view.rs`'s
/// `render_cell`) must keep exactly its content's size - with room for
/// the disabled slash it would be 44px wider than its row neighbours,
/// and the grid would jump sideways every time the current item moves
/// (never disabled either way, so no slash is ever drawn across it to
/// need the room for in the first place). Measured against the *real*
/// production `view()`, not a hand-built pair of elements: the first
/// row of folder A ("a0".."a3" at >=4 columns) with `current` set to
/// "a0" - cell 0 is the wrapped one, cell 1 a plain neighbour in the
/// same row, both the same `ImageCell` otherwise.
#[test]
fn current_cell_keeps_its_content_size_at_100_percent_and_at_larger() {
    let _guard = TEXT_SCALE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let renderer = headless_renderer();
    let mut gallery = two_folder_gallery();
    gallery.current = Some("a0".to_owned());

    // Wide enough that folder A's first row holds all 5 of its items as
    // one row (so cell 0, the current one, and cell 1, a plain
    // neighbour, are both children of the very first row node).
    let window_width = 1400.0_f32;
    let thumbnail_size = 224_u16;

    for (label, scale) in [
        ("100%", arama_env::TextScale::Default),
        ("Larger", arama_env::TextScale::Larger),
    ] {
        arama_theme::set_text_scale(scale);

        let mut element: iced::Element<'_, Message> = gallery.view(thumbnail_size, 1.0);
        let mut tree = Tree::new(element.as_widget());
        let limits = Limits::new(Size::ZERO, Size::new(window_width, 4000.0));
        let node = element
            .as_widget_mut()
            .layout(&mut tree, &renderer, &limits);
        let root = Layout::new(&node);

        let first_row = grid_rows_node(root)
            .children()
            .find(|child| child.children().len() > 0)
            .expect("folder A's first row must exist");
        let cells: Vec<_> = first_row.children().collect();
        assert!(
            cells.len() >= 2,
            "{label}: folder A's first row must hold at least the current cell and one \
             plain neighbour, got {} cell(s)",
            cells.len()
        );

        let current_bounds = cells[0].bounds();
        let neighbour_bounds = cells[1].bounds();

        eprintln!(
            "=== T102 {label}: current cell bounds={current_bounds:?}, \
             neighbour bounds={neighbour_bounds:?} ==="
        );

        assert_eq!(
            current_bounds.width, neighbour_bounds.width,
            "{label}: the current cell's wrapper must keep its content's width - a wider \
             current cell would jump the grid every time the current item moves"
        );
        assert_eq!(
            current_bounds.height, neighbour_bounds.height,
            "{label}: the current cell's wrapper must keep its content's height"
        );
    }

    arama_theme::set_text_scale(arama_env::TextScale::default());
}
