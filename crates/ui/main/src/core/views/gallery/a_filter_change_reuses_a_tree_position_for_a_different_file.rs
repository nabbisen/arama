//! T110 (review 209 round 4, R18; review 209 round 5 dispatch item 1,
//! the "key test"): `sensors_fire_without_a_message_from_the_test.rs`
//! proves a real `Sensor` fires unprompted from a real redraw. This
//! file proves the other half of R18's own premise - that a *reused*
//! tree position, now holding a *different* file after a filter
//! change, is requested for its own (new) file once its own sensor
//! fires for real, rather than staying keyed to whatever used to be
//! there.
//!
//! `media_preview::tracked` keys both of a cell's sensors by the
//! cell's own decode path (`view.rs`'s `media_preview::tracked(cell,
//! decode_path, ...)`). `Sensor::update`'s own source
//! (`iced_widget-0.14.2/src/sensor.rs`) resets `has_popped_in` the
//! moment the key changes and, on the very same `RedrawRequested` (this
//! crate's `Sensor`s are built with the default `delay: Duration::
//! ZERO`), re-arms and fires `on_show` again if still in range - this
//! is exactly the mechanism that must be proven against a *real* widget
//! tree, not a hand-called `update()`, since the whole question is
//! whether the key change is noticed by the real widget's own state,
//! carried across two renders by one `UserInterface::Cache` (the same
//! continuity primitive `filter_clear_focuses_filter_field.rs`'s own
//! `redraw`/`cache` pattern already relies on - this file borrows that
//! pattern directly rather than `Simulator`'s higher-level API, which
//! has no way to rebuild in place against a carried-forward `Cache`).
//!
//! One file visible at a time (filter "alpha" / "beta"), both filters
//! narrowing a two-file folder down to exactly one real, distinct,
//! decodable fixture - so the gallery's own tree shape (one cell) never
//! changes shape across the filter change, only content: the reused
//! tree position this test's own name promises.

use std::collections::BTreeMap;
use std::path::PathBuf;

use iced_test::core::renderer::Headless;
use iced_test::core::{Font, clipboard, mouse, time, window};
use iced_test::runtime::{UserInterface, user_interface};

use super::Gallery;
use super::message::Message;

type Renderer = iced_test::renderer::Renderer;

const THUMBNAIL_SIZE: u16 = 100;
const WINDOW: iced::Size = iced::Size::new(800.0, 600.0);
const SCALE: f32 = 1.0;

fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

fn icon(size: &str) -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../packaging/icons/hicolor/"
    ))
    .join(size)
    .join("io.github.nabbisen.arama.png")
}

/// "alpha" (32x32 icon) and "beta" (48x48 icon) - two distinct, real,
/// decodable files, so their decode paths (the sensors' own key) can
/// never be confused with one another.
fn two_file_folder() -> Gallery {
    let dir = PathBuf::from("/fixture/t110-r18-key-test");
    let mut inner = BTreeMap::new();
    inner.insert(
        "alpha".to_string(),
        icon("32x32").to_string_lossy().into_owned(),
    );
    inner.insert(
        "beta".to_string(),
        icon("48x48").to_string_lossy().into_owned(),
    );
    let mut outer = BTreeMap::new();
    outer.insert(dir, inner);

    let mut gallery = Gallery::new();
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, SCALE);
    gallery
}

/// Dispatches one real `RedrawRequested` through the real tree and
/// returns every `Message` it alone produced - the real analogue of
/// `sensors_fire_without_a_message_from_the_test.rs`'s `Simulator::
/// into_messages`, at this lower level.
fn redraw_and_collect(
    renderer: &mut Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Vec<Message> {
    let mut messages = Vec::new();
    let _ = raw.update(
        &[iced_test::core::Event::Window(
            window::Event::RedrawRequested(time::Instant::now()),
        )],
        mouse::Cursor::Unavailable,
        renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    messages
}

#[test]
fn the_new_occupant_of_a_reused_position_is_requested_once_its_own_sensor_fires() {
    let mut gallery = two_file_folder();
    let alpha_path = icon("32x32");
    let beta_path = icon("48x48");

    let mut renderer = headless_renderer();

    // Filter down to "alpha" alone - one cell, at the gallery's own
    // first (and only) tree position.
    let _ = gallery.update(Message::FilterChanged {
        filter: "alpha".to_owned(),
        window_scale_factor: SCALE,
    });

    let element = gallery.view(THUMBNAIL_SIZE, SCALE);
    let mut raw = UserInterface::build(
        element,
        WINDOW,
        user_interface::Cache::default(),
        &mut renderer,
    );
    let first_redraw = redraw_and_collect(&mut renderer, &mut raw);

    // Carry the real widget tree's own state (including both of
    // alpha's sensors' `last_key`/`has_popped_in`) forward across the
    // coming rebuild - the same continuity `filter_clear_focuses_
    // filter_field.rs` relies on for focus; here it is what lets the
    // Sensor notice its key changed at all. Taking the cache also ends
    // `raw`'s own borrow of `gallery` (via `element`), which the
    // `gallery.update()` calls below need.
    let cache = raw.into_cache();
    for message in first_redraw {
        let _ = gallery.update(message);
    }

    assert!(
        gallery.visibility.in_view().contains(&alpha_path),
        "this test's own premise: a real sensor's first redraw must report alpha in view \
         before the filter change below can mean anything - got {:?}",
        gallery.visibility.in_view()
    );
    assert!(
        !gallery.visibility.in_view().contains(&beta_path),
        "beta is not even in the tree yet - its path must not be in view"
    );

    // Filter down to "beta" alone instead - same tree shape (one
    // cell), a different file. Production's own `prune_and_reconcile`
    // (`update.rs`) removes alpha from `visibility` here since it is
    // no longer present; beta is not added - no sensor has reported it
    // yet, the same way a freshly-filtered-in cell always starts.
    let _ = gallery.update(Message::FilterChanged {
        filter: "beta".to_owned(),
        window_scale_factor: SCALE,
    });
    assert!(
        gallery.visibility.in_view().is_empty(),
        "alpha must be pruned the moment it leaves the filtered set, and beta must not yet be \
         in view - got {:?}",
        gallery.visibility.in_view()
    );

    let element = gallery.view(THUMBNAIL_SIZE, SCALE);
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    let second_redraw = redraw_and_collect(&mut renderer, &mut raw);

    eprintln!(
        "=== key test: the redraw after the filter change produced {second_redraw:?} ==="
    );

    let beta_in_view = second_redraw
        .iter()
        .any(|m| matches!(m, Message::CellInView(path, _, _) if *path == beta_path));
    let alpha_mentioned = second_redraw
        .iter()
        .any(|m| matches!(m, Message::CellInView(path, _, _) | Message::CellNear(path, _) if *path == alpha_path));

    assert!(
        beta_in_view,
        "the reused tree position must report its NEW occupant (beta) in view once its own \
         sensor fires on the real redraw after the key changed - got {second_redraw:?}"
    );
    assert!(
        !alpha_mentioned,
        "alpha is gone from the tree entirely - the real Sensor at this position must never \
         publish alpha's path again - got {second_redraw:?}"
    );

    // Ends `raw`'s own borrow of `gallery` (via `element`) so the
    // `gallery.update()` calls below are allowed.
    drop(raw);
    for message in second_redraw {
        let _ = gallery.update(message);
    }
    assert!(
        gallery.visibility.in_view().contains(&beta_path),
        "after applying the real sensor's own messages back, beta must be the one path in \
         view - got {:?}",
        gallery.visibility.in_view()
    );
    assert!(
        !gallery.visibility.in_view().contains(&alpha_path),
        "alpha must never reappear in the in-view set after leaving the tree - got {:?}",
        gallery.visibility.in_view()
    );
}
