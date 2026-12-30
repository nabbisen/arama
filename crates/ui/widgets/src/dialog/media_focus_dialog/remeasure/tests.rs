//! T110 (review 209 round 3, R12): confirms `MediaFocusDialog::
//! STRIP_SCROLLABLE_ID` resolves to a real, positive-width scrollable
//! in an actual rendered tree - the same "do the numbers exist at all"
//! level `crate::core::views::gallery::remeasure::tests` (main crate)
//! checks for the gallery, via the same `iced_test::Simulator::find`
//! path (confirmed, by reading `iced_test-0.14.0/src/simulator.rs`, to
//! call the real tree's own `operate()` - the identical primitive this
//! module's own `Find` uses). The strip only renders its scrollable at
//! all once `similar_media` is non-empty (`view.rs`'s own `if self.
//! similar_media.is_empty()` branch), so this test sets that field
//! directly rather than running a real (and here, irrelevant) cache
//! lookup.

use std::path::PathBuf;

use arama_env::cache_lookup_strategy::CacheLookupStrategy;
use iced::advanced::widget::Id;
use iced_test::selector::Target;

use super::super::MediaFocusDialog;
use super::super::types::SimilarMediaItem;

fn dialog_with_one_similar_item() -> MediaFocusDialog {
    let mut dialog = MediaFocusDialog::new(
        PathBuf::from("/fixture/current.png"),
        CacheLookupStrategy::default(),
        0.5,
        None,
        1.0,
    );
    dialog.similar_media = vec![SimilarMediaItem {
        path: "/fixture/similar.png".to_string(),
        thumbnail_path: None,
        similarity: 0.9,
    }];
    dialog.current_strip_index = Some(0);
    dialog
}

#[test]
fn the_strip_scrollable_id_resolves_to_real_positive_bounds_in_a_rendered_tree() {
    let dialog = dialog_with_one_similar_item();
    let element = dialog.view();

    let mut simulator = iced_test::Simulator::new(element);
    let target = simulator
        .find(Id::from(MediaFocusDialog::STRIP_SCROLLABLE_ID))
        .expect("STRIP_SCROLLABLE_ID must resolve to a real widget once the strip is non-empty");

    assert!(
        matches!(target, Target::Scrollable { .. }),
        "the id names a scrollable widget specifically, not some other kind: {target:?}"
    );
    assert!(
        target.bounds().width > 0.0,
        "the strip scrolls horizontally - its own bounds must have a positive width: {:?}",
        target.bounds()
    );
}
