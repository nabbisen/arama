//! T110 (review 209 round 3, R12): `super::Find`'s own `container`/
//! `scrollable` hooks read `Gallery::GRID_WIDTH_SENSOR_ID` and
//! `Gallery::SCROLLABLE_ID` by `Id` - this is the one place that checks
//! those ids are actually reachable, with real, positive bounds, in a
//! real rendered tree, rather than trusting the hand-copied pattern
//! from `app/src/core/update/keyboard.rs`'s own `find_focused_
//! collection` by inspection alone. `Message::Remeasured`'s own
//! handling of a `Measured` value (what the gallery does with these
//! numbers) is tested in `update/tests.rs`, with hand-built `Measured`
//! values - this file only answers "do the numbers exist at all",
//! using `iced_test::Simulator::find`, which runs the exact same
//! `Operation` machinery `iced::advanced::widget::operate` does
//! (confirmed by reading `iced_test-0.14.0/src/simulator.rs`'s own
//! `find`, which calls `UserInterface::operate` directly).

use std::collections::BTreeMap;
use std::path::PathBuf;

use iced::advanced::widget::Id;
use iced_test::selector::Target;

use super::super::Gallery;

fn one_file_folder() -> BTreeMap<PathBuf, BTreeMap<String, String>> {
    let mut inner = BTreeMap::new();
    inner.insert(
        "f0".to_string(),
        "/nonexistent-t110-remeasure.png".to_string(),
    );
    let mut outer = BTreeMap::new();
    outer.insert(PathBuf::from("/nonexistent-t110-remeasure-dir"), inner);
    outer
}

#[test]
fn the_scrollable_id_resolves_to_real_positive_bounds_in_a_rendered_tree() {
    let mut gallery = Gallery::default();
    let _ = gallery.set_dir_path_thumbnail_path_map(one_file_folder(), 100, 1.0);
    let element = gallery.view(100, 1.0);

    let mut simulator = iced_test::Simulator::new(element);
    let target = simulator
        .find(Id::from(Gallery::SCROLLABLE_ID))
        .expect("Gallery::SCROLLABLE_ID must resolve to a real widget in the rendered tree");

    assert!(
        matches!(target, Target::Scrollable { .. }),
        "the id names a scrollable widget specifically, not some other kind: {target:?}"
    );
    let bounds = target.bounds();
    assert!(
        bounds.height > 0.0,
        "a real scrollable's own bounds must have a positive height: {bounds:?}"
    );
}

#[test]
fn the_grid_width_sensor_id_resolves_to_real_positive_bounds_in_a_rendered_tree() {
    let mut gallery = Gallery::default();
    let _ = gallery.set_dir_path_thumbnail_path_map(one_file_folder(), 100, 1.0);
    let element = gallery.view(100, 1.0);

    let mut simulator = iced_test::Simulator::new(element);
    let target = simulator
        .find(Id::from(Gallery::GRID_WIDTH_SENSOR_ID))
        .expect("Gallery::GRID_WIDTH_SENSOR_ID must resolve to a real widget in the rendered tree");

    assert!(
        target.bounds().width > 0.0,
        "the grid width sensor's own bounds must have a positive width: {:?}",
        target.bounds()
    );
}
