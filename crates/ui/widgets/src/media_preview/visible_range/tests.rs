use super::*;

/// The gallery grid: 4 columns, 100px rows (cell + spacing), 40 items
/// (10 rows), scrolled so rows 3-5 are on screen (300..600 of a
/// 1000-tall content), a 300px-tall viewport.
#[test]
fn gallery_grid_wants_the_visible_rows_plus_one_screen_either_side() {
    let viewport = Viewport {
        scroll_offset: 300.0,
        viewport_extent: 300.0,
    };
    let range = wanted_item_range(viewport, 100.0, 4, 40);
    // Window: [300 - 300, 300 + 300 + 300] = [0, 900] -> rows 0..9 -> items 0..36.
    assert_eq!(range, 0..36);
}

#[test]
fn gallery_grid_at_the_very_top_never_asks_before_row_zero() {
    let viewport = Viewport {
        scroll_offset: 0.0,
        viewport_extent: 300.0,
    };
    let range = wanted_item_range(viewport, 100.0, 4, 40);
    // Window: [max(0, -300), 600] -> rows 0..6 -> items 0..24.
    assert_eq!(range, 0..24);
}

#[test]
fn gallery_grid_at_the_very_bottom_never_asks_past_the_last_item() {
    // 10 rows (0..10), viewport covers the last row and beyond.
    let viewport = Viewport {
        scroll_offset: 900.0,
        viewport_extent: 300.0,
    };
    let range = wanted_item_range(viewport, 100.0, 4, 40);
    assert_eq!(range.end, 40);
    assert!(range.start < 40);
}

#[test]
fn a_single_row_list_treats_columns_as_one_item_per_row() {
    // The strip: 20 items, each 150px (width + spacing) along the
    // horizontal axis, a 450px-wide viewport scrolled to 600px.
    let viewport = Viewport {
        scroll_offset: 600.0,
        viewport_extent: 450.0,
    };
    let range = wanted_item_range(viewport, 150.0, 1, 20);
    // Window: [600 - 450, 600 + 450 + 450] = [150, 1500] -> items 1..10 (150/150=1, 1500/150=10).
    assert_eq!(range, 1..10);
}

#[test]
fn an_empty_list_wants_nothing() {
    let viewport = Viewport {
        scroll_offset: 0.0,
        viewport_extent: 300.0,
    };
    assert_eq!(wanted_item_range(viewport, 100.0, 4, 0), 0..0);
}

#[test]
fn a_zero_row_extent_wants_nothing_rather_than_dividing_by_zero() {
    let viewport = Viewport {
        scroll_offset: 0.0,
        viewport_extent: 300.0,
    };
    assert_eq!(wanted_item_range(viewport, 0.0, 4, 40), 0..0);
}

/// Review 209, R9: `visible_item_range` is the same gallery-grid
/// viewport as the first test above, but with no margin at all -
/// exactly the rows on screen, items 12..24 (rows 3..6 of 4 columns).
#[test]
fn visible_item_range_has_no_margin_unlike_wanted_item_range() {
    let viewport = Viewport {
        scroll_offset: 300.0,
        viewport_extent: 300.0,
    };
    let visible = visible_item_range(viewport, 100.0, 4, 40);
    let wanted = wanted_item_range(viewport, 100.0, 4, 40);
    assert_eq!(visible, 12..24);
    assert!(
        wanted.start <= visible.start && wanted.end >= visible.end,
        "wanted must contain visible"
    );
    assert!(
        wanted != visible,
        "wanted must be strictly larger than visible when there is room to prefetch"
    );
}

#[test]
fn visible_item_range_at_the_very_top_never_asks_before_row_zero() {
    let viewport = Viewport {
        scroll_offset: 0.0,
        viewport_extent: 300.0,
    };
    assert_eq!(visible_item_range(viewport, 100.0, 4, 40), 0..12);
}

/// After a programmatic scroll (RFC 054 §3.5), the pairs list's
/// current pair can be well outside whatever the last real `on_scroll`
/// viewport reported - this proves the *math itself* has no notion of
/// "current item" (callers union it in separately, `store`'s own doc
/// comment), by checking a current item outside the computed range is
/// genuinely excluded, not silently widened.
#[test]
fn the_math_alone_does_not_know_about_a_current_item_outside_the_viewport() {
    let viewport = Viewport {
        scroll_offset: 0.0,
        viewport_extent: 300.0,
    };
    let range = wanted_item_range(viewport, 100.0, 1, 40);
    assert!(
        !range.contains(&39),
        "the last item is far outside this viewport"
    );
}
