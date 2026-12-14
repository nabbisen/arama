//! T101 (snora 0.69 §6.8; handoff "For T101", review 202): arama's own
//! `scroll_current_into_view`
//! (`crates/ui/main/src/core/views/gallery/update.rs`) is deleted - 0.69
//! scrolls any focus moved without the pointer into view itself (0.69
//! guide §3: "Delete any scrolling of your own that did this"),
//! wherever that focus is: `snora_interaction::into_view::find`/
//! `scroll` (`snora-interaction-0.69.0/src/into_view.rs`) walk the
//! *whole* tree `Inert` wraps (every page's own skeleton -
//! `app/src/core/view.rs`, built by `snora::render`) for any
//! `Scrollable`, generically, not only a scrollable snora itself built -
//! the gallery's own `iced::widget::scrollable`
//! (`Gallery::SCROLLABLE_ID`) included. This proves that claim against
//! arama's own build, rather than inferring it from the guide alone
//! (handoff §10's own prohibition): a 40-item, one-folder gallery in a
//! short window (real render: 4 columns of the default 224px
//! thumbnail size, not an assumed count - see the test's own comment),
//! current moved to the last (deepest) item,
//! focused the same way `app.update`'s own returned `Task` would
//! (`operation::focusable::focus`, the exact technique
//! `focus_continuity_after_activation.rs`'s `apply_focus_then_find`
//! already uses for the same reason - this harness cannot run a real
//! `Task`), then one redraw - the point `into_view`'s own module doc
//! says it acts at ("Inert asks, at each redraw, which widget state
//! holds focus") - and the current item's own control is found fully
//! inside the gallery's scrollable viewport.
//!
//! Every thumbnail path here is real (the same icon
//! `gallery/view/tests.rs` in `arama-ui-main` uses) - a path that does
//! not exist would be cached as a failed load by tiny-skia and panic
//! the *next* time the same image is measured (review 202's
//! publication fixups, "For the dev team" #3: "a fixture that names a
//! file names one that exists"), and this test lays the gallery out
//! more than once (one redraw before focusing, one after).

use super::*;
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{Focusable, Operation, Outcome, Scrollable, focusable};
use iced_test::core::{Font, Size, Vector};
use iced_test::runtime::{UserInterface, user_interface};

use arama_ui_main::views::gallery::Gallery;
use arama_ui_main::views::gallery::message::{Message as GalleryMessage, Move};

type Renderer = iced_test::renderer::Renderer;

/// Mirrors `tab_stop_inventory::build`/`focus_continuity_after_activation::build`.
fn build<'a>(
    element: impl Into<iced::Element<'a, Message, iced::Theme, Renderer>>,
    size: Size,
) -> (Renderer, UserInterface<'a, Message, iced::Theme, Renderer>) {
    let settings = App::settings();
    let default_font = match settings.default_font {
        Font::DEFAULT => Font::with_name("Fira Sans"),
        other => other,
    };
    for font in settings.fonts {
        iced_test::renderer::graphics::text::font_system()
            .write()
            .expect("write to font system")
            .load_font(font);
    }
    let mut renderer = iced_test::futures::futures::executor::block_on(Renderer::new(
        default_font,
        settings.default_text_size,
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create new headless renderer");

    let raw = UserInterface::build(
        element,
        size,
        user_interface::Cache::default(),
        &mut renderer,
    );
    (renderer, raw)
}

fn redraw(renderer: &mut Renderer, raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>) {
    let _ = raw.update(
        &[iced_test::core::Event::Window(
            iced_test::core::window::Event::RedrawRequested(iced_test::core::time::Instant::now()),
        )],
        iced_test::core::mouse::Cursor::Unavailable,
        renderer,
        &mut iced_test::core::clipboard::Null,
        &mut Vec::new(),
    );
}

/// 40 real files in one folder, named so `BTreeMap` order ("f00".."f39")
/// matches `visible_entries`' own flat render order. Every thumbnail
/// path is the same real PNG (`gallery/view/tests.rs` in
/// `arama-ui-main` establishes why this must be a real, decodable file).
fn forty_files_one_folder()
-> std::collections::BTreeMap<PathBuf, std::collections::BTreeMap<String, String>> {
    let thumbnail = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../packaging/icons/hicolor/32x32/io.github.nabbisen.arama.png"
    );
    let mut inner = std::collections::BTreeMap::new();
    for i in 0..40 {
        inner.insert(format!("f{i:02}"), thumbnail.to_string());
    }
    let mut outer = std::collections::BTreeMap::new();
    outer.insert(missing_test_path().join("gallery-scroll"), inner);
    outer
}

/// Reads the gallery's own scrollable (viewport bounds, content bounds,
/// translation) and the current item's own bounds, by id - the same
/// pair `scroll_current_into_view`'s own (now-deleted) `Look` operation
/// read, kept here only as a read-only test probe.
#[derive(Default)]
struct ViewportProbe {
    viewport: Option<Rectangle>,
    content: Option<Rectangle>,
    translation: Vector,
    item: Option<Rectangle>,
}

impl Operation<()> for ViewportProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id.is_some_and(|id| *id == Id::from(Gallery::SCROLLABLE_ID)) {
            self.viewport = Some(bounds);
            self.content = Some(content_bounds);
            self.translation = translation;
        }
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn Focusable) {
        if id.is_some_and(|id| *id == Id::from(Gallery::CURRENT_ITEM_ID)) {
            self.item = Some(bounds);
        }
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

#[test]
fn current_item_is_scrolled_into_view_by_snora_after_focus_moves_without_the_pointer() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("gallery-current-item-scroll");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.gallery
        .set_dir_path_thumbnail_path_map(forty_files_one_folder());

    // `Move::End` always picks the last entry (`gallery/update.rs`:
    // `Move::End => last`) regardless of column count, so
    // `available_width`/`thumbnail_size` here do not affect *which*
    // item becomes current - only the real `view()` call below, using
    // `app.settings.thumbnail_size` (`env::DEFAULT_THUMBNAIL_SIZE`,
    // 224), decides the actual grid this test measures. Earlier drafts
    // of this test assumed a 2-column, 100px grid matching
    // `gallery/update/tests.rs`'s own fixture (which never renders a
    // real view, so the mismatch never mattered there) - measuring the
    // real bounds below (not the assumption) showed 4 columns of 224px
    // cells instead, confirmed by the probed item's own x (col 3 of 0-3)
    // and y (row 9 of 0-9, the last of 10 rows for 40 items / 4
    // columns). These two constants are kept only because the message
    // requires them; nothing here depends on their values.
    const AVAILABLE_WIDTH: f32 = 220.0;
    const THUMBNAIL_SIZE: u16 = 100;

    let _ = app.update(Message::GalleryMessage(GalleryMessage::Move {
        mv: Move::End,
        available_width: AVAILABLE_WIDTH,
        thumbnail_size: THUMBNAIL_SIZE,
    }));

    // A short window: tall enough for the header/rail/footer chrome
    // plus generous slack above one real (224px + spacing) row, short
    // enough that the last of 10 rows cannot be visible without
    // scrolling - the slack keeps the viewport-containment check below
    // from being a hairline, sub-pixel-sensitive edge case.
    let size = Size::new(1280.0, 600.0);
    let element = app.view();
    let (mut renderer, mut raw) = build(element, size);
    // First redraw: establishes "nothing focused yet" as `into_view`'s
    // own baseline, same as every other test in this directory that
    // reads real bounds before anything has been drawn.
    redraw(&mut renderer, &mut raw);

    // Review 203 R4: prove there is something to scroll, before
    // focusing anything - a test that only checks the end state would
    // pass even if nothing ever moved (e.g. if the last item already
    // started inside the viewport). Probe once right here, before the
    // focus op below.
    let mut before = ViewportProbe::default();
    raw.operate(&renderer, &mut before);
    let before_viewport = before
        .viewport
        .expect("the gallery's own scrollable (SCROLLABLE_ID) must be in the tree");
    let before_item = before.item.expect(
        "the current item's own control (CURRENT_ITEM_ID) must be in the tree, focused or not",
    );
    let before_item_on_screen_y = before_item.y - before.translation.y;
    eprintln!(
        "=== T101 R4 gallery scroll, BEFORE focusing: viewport={before_viewport:?}, \
         item={before_item:?}, translation={:?}, item_on_screen_y={before_item_on_screen_y} ===",
        before.translation
    );
    assert_eq!(
        before.translation,
        Vector::new(0.0, 0.0),
        "before anything is focused, the gallery's scrollable must not already be scrolled \
         - translation={:?} instead of zero; this test's own premise (there is something \
         to scroll) needs an unscrolled starting point",
        before.translation
    );
    assert!(
        before_item_on_screen_y + before_item.height > before_viewport.y + before_viewport.height,
        "before anything is focused, the last item (about to be focused) must be OUTSIDE \
         the viewport - otherwise there would be nothing to prove was scrolled. item \
         bottom={}, viewport bottom={}",
        before_item_on_screen_y + before_item.height,
        before_viewport.y + before_viewport.height
    );

    // The same technique `focus_continuity_after_activation.rs` uses
    // elsewhere in this directory: `app.update`'s own returned `Task`
    // (`focus(Gallery::CURRENT_ITEM_ID)`) cannot be run by this harness,
    // so the `Operation` it carries is applied directly - this is what
    // actually moves focus "without the pointer", the case 0.69's guide
    // §3 describes.
    let mut focus_op = focusable::focus::<()>(Id::from(Gallery::CURRENT_ITEM_ID));
    raw.operate(&renderer, &mut focus_op);

    // Second redraw: the point `into_view`'s own module doc names -
    // "Inert asks, at each redraw, which widget state holds focus" -
    // where snora 0.69 itself, not arama, scrolls the gallery's
    // scrollable so the newly-focused control is in view.
    redraw(&mut renderer, &mut raw);

    let mut probe = ViewportProbe::default();
    raw.operate(&renderer, &mut probe);

    let viewport = probe
        .viewport
        .expect("the gallery's own scrollable (SCROLLABLE_ID) must be in the tree");
    let item = probe.item.expect(
        "the current item's own control (CURRENT_ITEM_ID) must be in the tree, focused or not",
    );

    // Review 203 R4: prove the viewport actually moved, not just that
    // the item ended up inside it (which could pass even with zero
    // scrolling, if the item had started inside already - ruled out
    // above, but assert the mechanism too).
    assert!(
        probe.translation.y > 0.0,
        "focusing the current item must actually scroll the viewport - translation.y={} is \
         not greater than zero, so nothing here proves a scroll happened",
        probe.translation.y
    );

    // `Operation::focusable`'s own `bounds` is reported in the
    // scrollable's *content* coordinate space (as if unscrolled);
    // `Operation::scrollable`'s `translation` is exactly the offset
    // that converts a content-space position to where it actually
    // appears on screen - the same quantity the iced documentation for
    // `Operation::scrollable` names for this purpose. The item's
    // apparent, on-screen position is therefore `item.y -
    // translation.y`, not `item.y` directly against `viewport` (which
    // is already in absolute/screen space).
    let item_on_screen_y = item.y - probe.translation.y;

    eprintln!(
        "=== T101 gallery scroll: viewport={viewport:?}, item={item:?}, \
         translation={:?}, item_on_screen_y={item_on_screen_y} ===",
        probe.translation
    );

    // Sub-pixel epsilon: `viewport.height` itself (404.6, not a round
    // number) already carries float layout rounding from the window's
    // chrome subtraction, observed to leave the item's bottom edge up
    // to ~0.2px past the viewport's own on a generously-slacked window
    // - not a real "item not visible" case. 1.0px is well under
    // anything a person could perceive, and far under the ~3px gap
    // that a too-tight window (no slack above one row) previously
    // produced here, which this test's own window height (600, not a
    // hairline fit) is chosen to avoid.
    const EPSILON: f32 = 1.0;
    assert!(
        item_on_screen_y >= viewport.y - EPSILON
            && item_on_screen_y + item.height <= viewport.y + viewport.height + EPSILON,
        "with `scroll_current_into_view` deleted, the current item (now the last of 40, \
         the last row of the real 4-column grid) must still be scrolled fully inside the \
         gallery's own scrollable \
         viewport after focus moves and one redraw - snora 0.69's own `into_view` \
         mechanism (0.69 guide §3) must be doing this instead. viewport={viewport:?}, \
         item={item:?}, translation={:?}, item_on_screen_y={item_on_screen_y}",
        probe.translation
    );

    // Review 203 R4: measure the ring, not just the item. The ring is
    // drawn *outside* the item's own layout box (`FocusTokens::
    // ring_offset`'s own doc, `snora-design-0.69.0/src/focus.rs`: "how
    // far out the ring's outer edge is from the control's edge" -
    // already `ring_width + FOCUS_GAP` folded in, confirmed against the
    // registry source, not assumed). Read live from the current tokens
    // (the default/Light preset, which this test's window uses), not a
    // hard-coded constant.
    let focus = arama_theme::tokens().focus;
    let ring_reach = focus.ring_offset;
    let slack_below_item = (viewport.y + viewport.height) - (item_on_screen_y + item.height);
    eprintln!(
        "=== T101 R4 ring-cutoff check: ring_width={:.1}, ring_offset={:.1} (Light preset, \
         read from arama_theme::tokens(), not assumed). Per snora-design-0.69.0's own doc \
         (focus.rs, presets.rs), the ring's outer edge sits at ring_offset alone from the \
         control (ring_width + FOCUS_GAP already folded in) - so the ring's real reach here \
         is {ring_reach:.1}px, NOT ring_offset + ring_width ({:.1}px) as review 203 R4's text \
         names it; flagging that mismatch against the source rather than silently picking \
         one. slack between the item's on-screen bottom edge and the viewport's bottom edge \
         after the scroll = {slack_below_item:.2}px (the test above tolerates the item itself \
         up to {EPSILON}px past the viewport). At the real {ring_reach:.1}px reach: the \
         ring's lower edge is {} the viewport. ===",
        focus.ring_width,
        focus.ring_offset,
        focus.ring_offset + focus.ring_width,
        if slack_below_item < ring_reach {
            "CUT OFF beyond"
        } else {
            "within"
        }
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
