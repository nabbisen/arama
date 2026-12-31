use std::collections::HashSet;
use std::path::PathBuf;

use iced::Size;

use super::Visibility;

fn path(name: &str) -> PathBuf {
    PathBuf::from(name)
}

#[test]
fn ordered_splits_near_into_in_view_and_margin_only_in_display_order() {
    let mut visibility = Visibility::new();
    visibility.mark_in_view(path("b"), Size::new(100.0, 100.0));
    visibility.mark_near(path("a"));
    visibility.mark_near(path("b"));
    visibility.mark_near(path("c"));

    let display_order = vec![path("a"), path("b"), path("c"), path("d")];
    let (visible, margin) = visibility.ordered(&display_order);

    assert_eq!(visible, vec![path("b")]);
    // "a" and "c" are near but not in view; "d" was never marked at all.
    assert_eq!(margin, vec![path("a"), path("c")]);
}

#[test]
fn unmarking_removes_from_the_right_set_only() {
    let mut visibility = Visibility::new();
    visibility.mark_near(path("a"));
    visibility.mark_in_view(path("a"), Size::new(50.0, 50.0));

    visibility.unmark_in_view(&path("a"));
    let (visible, margin) = visibility.ordered(&[path("a")]);
    assert!(visible.is_empty());
    assert_eq!(margin, vec![path("a")]);

    visibility.unmark_near(&path("a"));
    let (visible, margin) = visibility.ordered(&[path("a")]);
    assert!(visible.is_empty());
    assert!(margin.is_empty());
}

#[test]
fn retain_drops_paths_that_left_the_tree_entirely() {
    let mut visibility = Visibility::new();
    visibility.mark_in_view(path("kept"), Size::new(10.0, 10.0));
    visibility.mark_near(path("kept"));
    visibility.mark_in_view(path("gone"), Size::new(10.0, 10.0));
    visibility.mark_near(path("gone-too"));

    let still_present: HashSet<PathBuf> = [path("kept")].into_iter().collect();
    visibility.retain(&still_present);

    let (visible, margin) = visibility.ordered(&[path("kept"), path("gone"), path("gone-too")]);
    assert_eq!(visible, vec![path("kept")]);
    assert_eq!(margin, Vec::<PathBuf>::new());
}

#[test]
fn clear_empties_both_sets() {
    let mut visibility = Visibility::new();
    visibility.mark_in_view(path("a"), Size::new(10.0, 10.0));
    visibility.mark_near(path("b"));

    visibility.clear();

    let (visible, margin) = visibility.ordered(&[path("a"), path("b")]);
    assert!(visible.is_empty());
    assert!(margin.is_empty());
}

#[test]
fn a_path_shown_by_two_rows_stays_in_view_once_only_one_of_them_hides_it() {
    // Review 209, R22: the *Similarity pairs* list can legitimately
    // show the same file in two different rows at once. Row 1's own
    // sensor hiding must not un-mark the path entirely while row 2's
    // sensor still shows it - a `HashSet` could not tell "one of two
    // rows hid it" from "the only row showing it hid it", which left
    // row 2 unprotected from eviction and never re-requested (its own
    // `on_show` already fired once).
    let mut visibility = Visibility::new();
    let shared = path("shared-by-two-rows");

    // Row 1 and row 2 both show the same file: two `on_show`s for the
    // same path, exactly as two real sensors keyed by the same path
    // would report.
    visibility.mark_in_view(shared.clone(), Size::new(10.0, 10.0));
    visibility.mark_near(shared.clone());
    visibility.mark_in_view(shared.clone(), Size::new(10.0, 10.0));
    visibility.mark_near(shared.clone());

    // Row 1 scrolls out of view: one `on_hide` for each of its two
    // sensors.
    visibility.unmark_in_view(&shared);
    visibility.unmark_near(&shared);

    let (visible, _margin) = visibility.ordered(std::slice::from_ref(&shared));
    assert_eq!(
        visible,
        vec![shared.clone()],
        "row 2 still shows this path - it must still read as in view"
    );
    assert!(
        visibility.in_view().contains(&shared),
        "the shared path must not be evictable while row 2 still shows it"
    );

    // Row 2 also scrolls out: now the path is genuinely gone.
    visibility.unmark_in_view(&shared);
    visibility.unmark_near(&shared);
    let (visible, margin) = visibility.ordered(std::slice::from_ref(&shared));
    assert!(visible.is_empty());
    assert!(margin.is_empty());
}

#[test]
fn last_known_size_tracks_the_most_recent_report() {
    let mut visibility = Visibility::new();
    assert_eq!(visibility.last_known_size(), None);

    visibility.mark_in_view(path("a"), Size::new(100.0, 100.0));
    assert_eq!(visibility.last_known_size(), Some(Size::new(100.0, 100.0)));

    visibility.note_resize(Size::new(150.0, 150.0));
    assert_eq!(visibility.last_known_size(), Some(Size::new(150.0, 150.0)));
}
