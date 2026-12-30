use super::{scanning_text, truncation_notice_text};

#[test]
fn no_notice_when_nothing_was_truncated() {
    assert_eq!(truncation_notice_text(50, 50), None);
    assert_eq!(truncation_notice_text(3, 3), None);
    assert_eq!(truncation_notice_text(0, 0), None);
}

#[test]
fn notice_names_both_counts_when_truncated() {
    let notice = truncation_notice_text(50, 287).expect("287 > 50 must produce a notice");
    assert!(notice.contains("50"), "{notice}");
    assert!(notice.contains("287"), "{notice}");
    assert!(!notice.contains('{'), "{notice}");
}

#[test]
fn scanning_text_is_generic_before_a_total_is_known() {
    let text = scanning_text(0, 0);
    assert!(!text.contains('0'), "{text}");
    assert!(!text.contains('{'), "{text}");
}

#[test]
fn scanning_text_names_both_counts_once_a_total_is_known() {
    let text = scanning_text(37, 120);
    assert!(text.contains("37"), "{text}");
    assert!(text.contains("120"), "{text}");
    assert!(!text.contains('{'), "{text}");
}

// ---------------------------------------------------------------------
// T104 (handoff §7): Close stays on screen, in every state, at every
// window size, with a long list - and the score shown the one way the
// media-focus strip already shows it.
// ---------------------------------------------------------------------
//
// Run first against unmodified `main`'s `view()` (`git show
// 3f7cf91:crates/ui/widgets/src/dialog/similar_pairs_dialog/view.rs`
// checked out into a scratch copy): both long-list tests below failed,
// each reporting Close's bounds extending past the window's bottom
// edge - see the review-request package's `main-failure.txt` for the
// literal `cargo test` output. The searching-state test failed
// differently there: it found *no* Tab stop at all (the early return
// had no footer), so it panicked inside `close_button_bounds` itself
// ("must have a Tab stop"), not in `assert_inside_window` - both are
// the same root cause this task fixes (no Close in that state).

use std::sync::{Arc, Mutex};

use iced::Size;
use iced_test::core::layout::Limits;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::Tree;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome};
use iced_test::core::{Font, Layout, Rectangle};
use iced_test::runtime::{UserInterface, user_interface};

/// `arama_theme::set_text_scale` is a process-global atomic - this
/// crate's `widgets` test binary has not touched it before
/// `current_pair_row_keeps_its_content_size_at_100_percent_and_at_larger`
/// below, which is the first test in this binary to; guarded the same
/// way `crates/theme/src/tests.rs`'s own `THEME_TEST_LOCK` and
/// `arama-ui-main`'s `gallery/view/tests.rs`'s own
/// `TEXT_SCALE_TEST_LOCK` guard it there, so a future test elsewhere in
/// this binary that also reads `arama_theme::tokens()` cannot race it.
static TEXT_SCALE_TEST_LOCK: Mutex<()> = Mutex::new(());

use super::super::types::{SimilarPair, SimilarPairItem};
use super::super::{SimilarPairsDialog, message::Message};

type Renderer = iced_test::renderer::Renderer;

/// `ICED_TEST_BACKEND` (`.cargo/config.toml`: `tiny-skia`) so this runs
/// on the same renderer on every machine - the same reasoning
/// `context_menu/placement/tests.rs`'s own `headless_renderer` gives.
fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

fn dir_node() -> swdir::DirNode {
    swdir::DirNode {
        path: std::path::PathBuf::from("/nonexistent-t104-fixture"),
        sub_dirs: vec![],
        files: vec![],
    }
}

fn pair(index: usize) -> SimilarPair {
    SimilarPair {
        left: SimilarPairItem {
            path: format!("/fixture/t104-{index}-left.jpg"),
            thumbnail_path: None,
        },
        right: SimilarPairItem {
            path: format!("/fixture/t104-{index}-right.jpg"),
            thumbnail_path: None,
        },
        similarity: 0.9,
    }
}

/// More pairs than fit at any window size this test checks (each pair
/// row is at least `MAX_THUMBNAIL_SIZE` = 384px tall) - the shape T103's
/// real capture found, not a one-item list that happens to fit.
fn dialog_with_a_long_list() -> SimilarPairsDialog {
    let pairs = (0..40).map(pair).collect();
    SimilarPairsDialog::new(dir_node(), Some(pairs), 0.0, None, 1.0)
}

fn dialog_while_searching() -> SimilarPairsDialog {
    SimilarPairsDialog::new(dir_node(), None, 0.0, None, 1.0)
}

/// One focus target's id and laid-out bounds - mirrors
/// `app/src/core/tests/tab_stop_inventory.rs`'s own `Stop`/`Inventory`,
/// a second instance of the same small technique rather than a
/// cross-crate dependency on that file's private items.
struct Inventory {
    stops: Vec<(Option<Id>, Rectangle)>,
}

impl<T> Operation<T> for Inventory {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn Focusable) {
        self.stops.push((id.cloned(), bounds));
    }

    fn finish(&self) -> Outcome<T> {
        Outcome::None
    }
}

/// Close's own laid-out bounds, for `dialog.view()` rendered inside a
/// window of `window` size - through iced's real layout engine, one
/// redraw pass first so bounds are real (not the zero rectangle an
/// un-drawn tree reports), the same two-step `tab_stop_inventory.rs`
/// already uses. Panics if Close is not a Tab stop at all (the
/// searching state's pre-fix shape, see the module doc above) -
/// callers that need to tell "missing" apart from "off-window" check
/// for that message, not a `None` return.
fn close_button_bounds(dialog: &SimilarPairsDialog, window: Size) -> Rectangle {
    let mut renderer = headless_renderer();
    let element = dialog.view();
    let mut raw = UserInterface::build(
        element,
        window,
        user_interface::Cache::default(),
        &mut renderer,
    );

    let _ = raw.update(
        &[iced_test::core::Event::Window(
            iced_test::core::window::Event::RedrawRequested(iced_test::core::time::Instant::now()),
        )],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );

    let mut op = Inventory { stops: Vec::new() };
    raw.operate(&renderer, &mut operation::black_box::<Message, _>(&mut op));

    op.stops
        .into_iter()
        .find(|(id, _)| id.as_ref() == Some(&Id::from(SimilarPairsDialog::CLOSE_BUTTON_ID)))
        .map(|(_, bounds)| bounds)
        .expect(
            "the similar pairs dialog must have a Tab stop at its own Close button \
             (CLOSE_BUTTON_ID) in this state",
        )
}

/// A degenerate (zero-area) rectangle is not "on screen" even though its
/// `y + height <= window.height` trivially holds - found the hard way,
/// against unmodified `main`'s view: Close's bounds there were
/// `height: 0.0` (width also shrunk to its inner label's own width, not
/// the button's), not a positive rectangle past the window's edge. Same
/// starvation shape `app/src/core/tests/layout_matrix.rs`'s own
/// `is_legitimately_zero_area` doc comment describes for a different
/// screen: a `Shrink` column with a too-tall earlier sibling starves a
/// *later* real control to nothing, rather than letting it overflow
/// with positive out-of-window bounds. Both shapes mean the same thing
/// for a user - Close cannot be seen - so both must fail here.
fn assert_inside_window(bounds: Rectangle, window: Size, how: &str) {
    assert!(
        bounds.width > 0.0 && bounds.height > 0.0,
        "{how}: Close's bounds {bounds:?} have zero area - starved to nothing by an \
         earlier sibling over-consuming space, the same root cause as being pushed \
         past the window's edge (T103's finding, review 204 round 2): either way \
         Close cannot be seen"
    );
    assert!(
        bounds.y >= -0.01,
        "{how}: Close's bounds {bounds:?} open above the window's top edge ({window:?})"
    );
    assert!(
        bounds.y + bounds.height <= window.height + 0.01,
        "{how}: Close's bounds {bounds:?} extend past the window's bottom edge \
         ({window:?}) - this is T103's finding (review 204 round 2): the list's \
         scrollable grew to its content's height instead of the room left, pushing \
         the footer (Close) off screen"
    );
    assert!(
        bounds.x >= -0.01 && bounds.x + bounds.width <= window.width + 0.01,
        "{how}: Close's bounds {bounds:?} extend past the window's width ({window:?})"
    );
}

const MIN_WINDOW: Size = Size::new(760.0, 520.0);
const LAUNCH_WINDOW: Size = Size::new(1280.0, 720.0);

#[test]
fn close_is_on_screen_with_a_long_list_at_the_minimum_window_size() {
    let dialog = dialog_with_a_long_list();
    let bounds = close_button_bounds(&dialog, MIN_WINDOW);
    assert_inside_window(bounds, MIN_WINDOW, "a long list at the 760x520 minimum");
}

#[test]
fn close_is_on_screen_with_a_long_list_at_the_launch_window_size() {
    let dialog = dialog_with_a_long_list();
    let bounds = close_button_bounds(&dialog, LAUNCH_WINDOW);
    assert_inside_window(
        bounds,
        LAUNCH_WINDOW,
        "a long list at the 1280x720 launch size",
    );
}

#[test]
fn close_is_on_screen_while_searching_at_the_minimum_window_size() {
    let dialog = dialog_while_searching();
    let bounds = close_button_bounds(&dialog, MIN_WINDOW);
    assert_inside_window(
        bounds,
        MIN_WINDOW,
        "the searching state at the 760x520 minimum",
    );
}

#[test]
fn close_is_on_screen_while_searching_at_the_launch_window_size() {
    let dialog = dialog_while_searching();
    let bounds = close_button_bounds(&dialog, LAUNCH_WINDOW);
    assert_inside_window(
        bounds,
        LAUNCH_WINDOW,
        "the searching state at the 1280x720 launch size",
    );
}

// ---------------------------------------------------------------------
// R1 (review 205, round 1): every row's score badge must be the same
// width, current row or not - a bare row inside the list's `Shrink`
// column used to fill the whole dialog's width via `similarity_badge`'s
// own `.width(Fill)`, while the *current* row's badge (wrapped, with
// its two thumbnails, in `snora::design::control`) was clamped to only
// those thumbnails' own width. The result, measured directly in the
// real-window capture review 205 cited: a 99.8% row's bar rendered
// 1171px wide, a 99.9% row's only 708px - the lower score reading as
// the larger bar. Confirmed failing against commit `27dfddf` (this
// task's starting point, `view.rs` only reverted to that commit's
// content so the new `SCORE_BADGE_ID` constant - added this round to
// `similar_pairs_dialog.rs`, not `view.rs` - still compiles): no
// container anywhere carries that id yet, so `widths.len() >= 2` fails
// with `found: []` - see the review-request package's
// `main-failure-widgets-crate-r1.txt`.
// ---------------------------------------------------------------------

/// Every `container`'s bounds carrying `target` - `container`-like
/// widgets (including a bare `row`, per `iced_widget::row::operate`)
/// report a bound to `Operation::container` even when, as most of the
/// tree's containers do, `id` is `None`; this keeps only the ones this
/// task gave an explicit id, in the order the tree was built (one per
/// pair row, in list order) - the same `container`-bounds channel
/// `Inventory` above reads for `Close`, just filtered differently.
struct ContainerBoundsById {
    target: Id,
    found: Vec<Rectangle>,
}

impl<T> Operation<T> for ContainerBoundsById {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.target) {
            self.found.push(bounds);
        }
    }

    fn finish(&self) -> Outcome<T> {
        Outcome::None
    }
}

/// Every score badge's own laid-out width, in list order - the same
/// build-then-redraw-then-operate shape `close_button_bounds` uses.
fn score_badge_widths(dialog: &SimilarPairsDialog, window: Size) -> Vec<f32> {
    let mut renderer = headless_renderer();
    let element = dialog.view();
    let mut raw = UserInterface::build(
        element,
        window,
        user_interface::Cache::default(),
        &mut renderer,
    );

    let _ = raw.update(
        &[iced_test::core::Event::Window(
            iced_test::core::window::Event::RedrawRequested(iced_test::core::time::Instant::now()),
        )],
        iced_test::core::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );

    let mut op = ContainerBoundsById {
        target: Id::from(SimilarPairsDialog::SCORE_BADGE_ID),
        found: Vec::new(),
    };
    raw.operate(&renderer, &mut operation::black_box::<Message, _>(&mut op));

    op.found.into_iter().map(|bounds| bounds.width).collect()
}

/// A long list, each row a different similarity (descending, so row 0
/// is the *current* row - `SimilarPairsDialog::new` defaults
/// `current_pair_index` to `Some(0)` - and every later row is not):
/// both shapes R1 found distinct (`control`-clamped vs. bare-row-filled)
/// are exercised in one dialog, not just one of them.
fn dialog_with_a_long_list_of_varied_similarities() -> SimilarPairsDialog {
    let pairs: Vec<SimilarPair> = (0..40)
        .map(|index| SimilarPair {
            left: SimilarPairItem {
                path: format!("/fixture/t104-r1-{index}-left.jpg"),
                thumbnail_path: None,
            },
            right: SimilarPairItem {
                path: format!("/fixture/t104-r1-{index}-right.jpg"),
                thumbnail_path: None,
            },
            similarity: 0.999 - (index as f32) * 0.01,
        })
        .collect();
    SimilarPairsDialog::new(dir_node(), Some(pairs), 0.0, None, 1.0)
}

#[test]
fn every_row_score_badge_is_the_same_width_whether_current_or_not() {
    let dialog = dialog_with_a_long_list_of_varied_similarities();
    let widths = score_badge_widths(&dialog, LAUNCH_WINDOW);

    assert!(
        widths.len() >= 2,
        "expected at least two score badges (one current, one not) to compare - \
         found: {widths:?}"
    );
    let first = widths[0];
    assert!(
        first > 0.0,
        "a score badge's width must not be zero: {widths:?}"
    );
    for (index, width) in widths.iter().enumerate() {
        assert!(
            (width - first).abs() < 0.5,
            "row {index}'s score badge is {width}px wide, row 0's (the *current* row) \
             is {first}px wide - every row's bar must be the same length regardless of \
             which row is current (review 205, R1): {widths:?}"
        );
    }
}

#[test]
fn a_higher_score_s_badge_is_never_narrower_than_a_lower_score_s() {
    // Row order matches `dialog_with_a_long_list_of_varied_similarities`'s
    // own descending similarity, so `widths[i]` is a strictly higher
    // score than `widths[i + 1]` for every `i`.
    let dialog = dialog_with_a_long_list_of_varied_similarities();
    let widths = score_badge_widths(&dialog, LAUNCH_WINDOW);

    // Without this, an empty `widths` (no score badge found at all, as
    // on unmodified `27dfddf`) would make the loop below vacuously
    // pass - the one shape this test must not let through quietly.
    assert_eq!(
        widths.len(),
        40,
        "expected one score badge per row (40 pairs) - found: {widths:?}"
    );

    for (index, pair) in widths.windows(2).enumerate() {
        let (higher_score_width, lower_score_width) = (pair[0], pair[1]);
        assert!(
            higher_score_width + 0.5 >= lower_score_width,
            "row {index}'s badge (the higher score) is {higher_score_width}px wide, row \
             {}'s (the lower score) is {lower_score_width}px wide - a higher score's bar \
             must never render narrower than a lower score's (review 205, R1): {widths:?}",
            index + 1
        );
    }
}

// ---------------------------------------------------------------------
// The score: one function, so the pair list and the media-focus strip
// cannot drift apart.
// ---------------------------------------------------------------------

#[derive(Clone)]
struct CollectAllText {
    collected: Arc<Mutex<Vec<iced_test::selector::Target>>>,
}

impl iced_test::Selector for CollectAllText {
    type Output = ();

    fn select(&mut self, candidate: iced_test::selector::Candidate<'_>) -> Option<Self::Output> {
        if matches!(candidate, iced_test::selector::Candidate::Text { .. }) {
            self.collected
                .lock()
                .unwrap()
                .push(iced_test::selector::Target::from(candidate));
        }
        None
    }

    fn description(&self) -> String {
        "collect every Target::Text in the tree".to_owned()
    }
}

/// Every text label rendered inside `element` - the same shared-
/// accumulator technique `app/src/core/tests/layout_probe.rs`'s own
/// `find_all_text` uses (a second, crate-local copy: that one is
/// private to `app`'s own test binary).
fn collect_text<'a, M: Clone + 'a>(
    element: impl Into<iced::Element<'a, M, iced::Theme, iced::Renderer>>,
) -> Vec<String> {
    let collected = Arc::new(Mutex::new(Vec::new()));
    let selector = CollectAllText {
        collected: collected.clone(),
    };
    let mut simulator = iced_test::Simulator::new(element.into());
    let _ = simulator.find(selector);
    Arc::try_unwrap(collected)
        .expect("no other reference survives Simulator::find")
        .into_inner()
        .unwrap()
        .into_iter()
        .filter_map(|target| match target {
            iced_test::selector::Target::Text { content, .. } => Some(content),
            _ => None,
        })
        .collect()
}

/// Handoff §6.3/§9: the pair list must show the similarity the same way
/// the media-focus strip's own `similarity_badge` does ("99.8 %", one
/// decimal) - through that one function, not a second copy of the
/// formatting. Proven by rendering both for the identical value and
/// comparing their text, not by hard-coding "99.8 %" here (which could
/// not tell "both agree" apart from "both happen to match today").
#[test]
fn pair_list_score_text_matches_the_strip_score_text_for_the_same_value() {
    let similarity = 0.998_f32;

    let badge_text = collect_text(crate::similarity_badge::<()>(similarity))
        .into_iter()
        .find(|t| t.contains('%'))
        .expect("similarity_badge must render a percentage label");

    let one_pair = SimilarPair {
        left: SimilarPairItem {
            path: "/fixture/t104-score-left.jpg".to_owned(),
            thumbnail_path: None,
        },
        right: SimilarPairItem {
            path: "/fixture/t104-score-right.jpg".to_owned(),
            thumbnail_path: None,
        },
        similarity,
    };
    let dialog = SimilarPairsDialog::new(dir_node(), Some(vec![one_pair]), 0.0, None, 1.0);

    let list_texts = collect_text(dialog.view());
    assert!(
        list_texts.iter().any(|t| t == &badge_text),
        "the pair list's own score text must match the strip's (`similarity_badge`) \
         text for the same value ({badge_text:?}) - found instead: {list_texts:?}"
    );
}

/// Handoff T102 §6.11: the current pair row's own wrapper
/// (`snora::design::control(..).mark_alone().padding(0)`, `view.rs`'s
/// `row_element`) must keep exactly its content's size - with room for
/// the disabled slash it would be wider than a neighbouring row (never
/// disabled either way, so no slash is ever drawn across it). Measured
/// against the real production `view()`: `dialog_with_a_long_list()`'s
/// own constructor already sets `current_pair_index = Some(0)`
/// (`SimilarPairsDialog::new`), so pair 0 is the wrapped row and pair 1
/// a plain neighbour, both built from the identical `row_content`
/// shape (same fixed-width score badge, same two thumbnail sizes).
/// Walks the real layout tree the same way
/// `arama-ui-main`'s `gallery/view/tests.rs`'s `grid_rows_node` does,
/// through the exact wrapper chain `view()` builds: `column![status,
/// truncation_notice, header, body, footer]` (root) -> `body`'s
/// `mouse_area` (transparent - returns its inner node verbatim, no
/// `Node` of its own, same as the gallery's) -> the `scrollable` ->
/// its content, `pairs_columns`, directly (no container between them
/// here) -> pair 0's and pair 1's own nodes, each one child of
/// `pairs_columns`.
#[test]
fn current_pair_row_keeps_its_content_size_at_100_percent_and_at_larger() {
    let _guard = TEXT_SCALE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let dialog = dialog_with_a_long_list();

    // Wide enough for two thumbnails plus the score badge's own fixed
    // width; tall enough that laying every one of the 40 pairs out
    // (this is a plain column, never scrolled away by this raw
    // `layout()` call) does not matter either way.
    let window_width = 1000.0_f32;

    for (label, scale) in [
        ("100%", arama_env::TextScale::Default),
        ("Larger", arama_env::TextScale::Larger),
    ] {
        arama_theme::set_text_scale(scale);

        // A fresh renderer per iteration, not one reused across both -
        // `iced_tiny_skia`'s own raster cache panics ("Image should be
        // allocated", `raster.rs:146`) the *second* time the same
        // nonexistent path (every thumbnail here is a fixture path that
        // does not exist on disk, by design - see the module doc on why
        // that is safe for a pure `layout()` call) is measured through
        // one renderer - confirmed by reproducing it directly: this
        // test, run in isolation, panicked on the `Larger` iteration
        // before this fix, with the exact same message and location.
        // Each iteration gets its own renderer so the cache never sees
        // a path twice.
        let renderer = headless_renderer();

        let mut element: iced::Element<'_, Message> = dialog.view();
        let mut tree = Tree::new(element.as_widget());
        let limits = Limits::new(Size::ZERO, Size::new(window_width, 20000.0));
        let node = element
            .as_widget_mut()
            .layout(&mut tree, &renderer, &limits);
        let root = Layout::new(&node);

        let body = root.child(3); // mouse_area (transparent) -> scrollable
        let pairs_columns = body.child(0); // pairs_columns, scrollable's content directly
        let current_row = pairs_columns.child(0); // pair 0: current_pair_index == Some(0)
        let neighbour_row = pairs_columns.child(1); // pair 1: a plain neighbour

        let current_bounds = current_row.bounds();
        let neighbour_bounds = neighbour_row.bounds();

        eprintln!(
            "=== T102 {label}: current pair row bounds={current_bounds:?}, \
             neighbour pair row bounds={neighbour_bounds:?} ==="
        );

        assert_eq!(
            current_bounds.width, neighbour_bounds.width,
            "{label}: the current pair row's wrapper must keep its content's width - a \
             wider current row would shift the list sideways every time the current \
             pair changes"
        );
        assert_eq!(
            current_bounds.height, neighbour_bounds.height,
            "{label}: the current pair row's wrapper must keep its content's height"
        );
    }

    arama_theme::set_text_scale(arama_env::TextScale::default());
}
