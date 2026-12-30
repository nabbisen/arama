//! T110 (review 209 round 4, R18; review 209 round 5 dispatch item 1):
//! the whole premise of the sensor redesign is that a cell reports
//! itself in view *on its own*, from a real redraw, with no site
//! needing to enumerate "what could have moved a cell into view" any
//! more. Every test written so far for this change (`update/tests.rs`,
//! both dialogs' own equivalents) proves `Gallery::update` reacts
//! correctly to a `CellNear`/`CellInView` message - but every one of
//! them *sends that message by hand*, which only proves the reaction,
//! not that a real [`iced_widget::sensor::Sensor`] ever produces it
//! unprompted.
//!
//! This test closes that gap: it builds a real, small, fits-on-screen
//! `Gallery`, renders it through `Gallery::view()` into a real
//! `iced_test::Simulator` (the same technique `app/src/core/tests.rs`'s
//! `phase_0_2b_does_simulator_snapshot_render_here` already uses for a
//! whole `App`), calls `Simulator::snapshot()` *once* - which, per its
//! own doc comment and source (`iced_test-0.14.0/src/simulator.rs`),
//! dispatches one real `Event::Window(window::Event::RedrawRequested)`
//! through `UserInterface::update` before drawing - and then reads back
//! every message that redraw alone produced
//! (`Simulator::into_messages`). The test itself never constructs or
//! sends a single `gallery::message::Message` - if this passes, the
//! messages found came only from `Sensor::update`'s own `shell.publish`
//! calls (`iced_widget-0.14.2/src/sensor.rs`), confirmed by reading that
//! source: on `RedrawRequested`, a cell within `anticipate` of the
//! viewport that has not already popped in sets `has_popped_in` and
//! (since this crate's `Sensor::delay` is left at its `Duration::ZERO`
//! default) publishes `on_show` in that very call, no second frame
//! needed.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::message::Message;
use super::Gallery;

/// Same real, decodable fixture `view/tests.rs`'s own `thumbnail()`
/// uses, for the same reason: tiny-skia 0.14 panics the second time it
/// measures an image whose first load already failed
/// (`iced_tiny_skia-0.14.0/src/raster.rs`), and `Simulator::snapshot`
/// draws, not just lays out.
fn thumbnail() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../packaging/icons/hicolor/32x32/io.github.nabbisen.arama.png"
    )
    .to_owned()
}

/// One folder, three files - small enough that a default-sized
/// `Simulator` (1024x768) shows every cell with no scrolling needed,
/// so every one of them is within the inner sensor's zero-anticipation
/// "strictly in view" range on the very first redraw.
fn small_gallery() -> Gallery {
    let dir = PathBuf::from("/fixture/t110-r18-sensor-proof");
    let mut inner = BTreeMap::new();
    for i in 0..3 {
        inner.insert(format!("f{i}"), thumbnail());
    }
    let mut outer = BTreeMap::new();
    outer.insert(dir, inner);

    let mut gallery = Gallery::new();
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, 1.0);
    gallery
}

#[test]
fn a_redraw_alone_reports_every_on_screen_cell_near_and_in_view() {
    const THUMBNAIL_SIZE: u16 = 100;
    const WINDOW_SCALE_FACTOR: f32 = 1.0;

    let gallery = small_gallery();
    let decode_path = PathBuf::from(thumbnail());

    let element = gallery.view(THUMBNAIL_SIZE, WINDOW_SCALE_FACTOR);
    let mut simulator = iced_test::Simulator::new(element);
    let theme = arama_theme::iced_theme();

    // The one and only event this test ever puts through the tree: a
    // real redraw, same as any other frame - no `Message` of this
    // test's own construction anywhere above this line.
    let _snapshot = simulator
        .snapshot(&theme)
        .expect("a real headless renderer must draw this small a gallery without failing");

    let messages: Vec<Message> = simulator.into_messages().collect();

    let near_count = messages
        .iter()
        .filter(|m| matches!(m, Message::CellNear(path, _) if *path == decode_path))
        .count();
    let in_view_count = messages
        .iter()
        .filter(|m| matches!(m, Message::CellInView(path, _, _) if *path == decode_path))
        .count();

    eprintln!(
        "=== sensor-proof: {} message(s), {near_count} CellNear, {in_view_count} CellInView \
         for the fixture's shared thumbnail path ===",
        messages.len()
    );

    assert!(
        near_count >= 3,
        "all three cells share one fixture path, so the outer sensor's on_show must have fired \
         once per cell (>= 3), unprompted by any message this test sent - got {near_count} \
         (all messages: {messages:?})"
    );
    assert!(
        in_view_count >= 3,
        "all three cells share one fixture path, so the inner sensor's on_show must have fired \
         once per cell (>= 3) too, unprompted by any message this test sent - got \
         {in_view_count} (all messages: {messages:?})"
    );
}
