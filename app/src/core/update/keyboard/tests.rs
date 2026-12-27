use super::*;

const TAB: Key = Key::Named(Named::Tab);
const F6: Key = Key::Named(Named::F6);

// --- T087 rework (review 202 round 2, R10) ------------------------------
//
// `app/src/core/tests/collection_key_routing.rs`'s own
// `arrow_does_nothing_when_no_collection_has_focus` builds `RoutingResult
// { focused: None, .. }` by hand - a fair test of `handle_collection_key_
// routed`, but not of `find_focused_collection` itself, which is what
// could actually be wrong: a bug there could report `Some(_)` for a
// control that is not one of the four collections, or `None` for one
// that is, and that test would never see it. This runs the real
// `find_focused_collection` `Operation` (this module's own, right above)
// against a `UserInterface` built from the real `App::view()`, with
// focus placed by the real focus mechanism - `operation::focusable::
// focus` by id for the *Similar pairs* button (it has one,
// `arama_ui_layout::header::Header::SIMILAR_PAIRS_BUTTON_ID`), and by
// position (`FocusAt`, the same technique `app/src/core/tests/
// similarity_slider_left_arrow.rs` and `focus_continuity_after_
// activation.rs`'s own `tap_enter_at` already use for a control with no
// id) for the folder field and the thumbnail-size slider, neither of
// which has one.
mod real_routing {
    use super::*;
    use iced_test::core::renderer::Headless;
    use iced_test::core::widget::Id;
    use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome, focusable};
    use iced_test::core::{Font, Rectangle, Size};
    use iced_test::runtime::{UserInterface, user_interface};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    type Renderer = iced_test::renderer::Renderer;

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

    fn redraw(
        renderer: &mut Renderer,
        raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
    ) {
        let _ = raw.update(
            &[iced_test::core::Event::Window(
                iced_test::core::window::Event::RedrawRequested(
                    iced_test::core::time::Instant::now(),
                ),
            )],
            iced_test::core::mouse::Cursor::Unavailable,
            renderer,
            &mut iced_test::core::clipboard::Null,
            &mut Vec::new(),
        );
    }

    /// Focuses exactly the stop at `target` (position in traversal
    /// order) - mirrors `focus_continuity_after_activation.rs`'s own
    /// `FocusAt`, for the folder field and the slider, neither of which
    /// has a stable id.
    struct FocusAt {
        target: usize,
        current: usize,
        hit: bool,
    }

    impl Operation<()> for FocusAt {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
            operate(self);
        }

        fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
            if self.current == self.target {
                state.focus();
                self.hit = true;
            }
            self.current += 1;
        }

        fn finish(&self) -> Outcome<()> {
            Outcome::None
        }
    }

    /// Lists every focus target in traversal order, flagging which ones
    /// are a `text_input` specifically (`Operation::text_input`, a
    /// separate hook from `focusable` - every `Operation` gets both for
    /// a text input: this reads it without needing a stable id either).
    struct Stops {
        ids: Vec<Option<Id>>,
        text_inputs: Vec<usize>,
    }

    impl Operation<()> for Stops {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
            operate(self);
        }

        fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, _state: &mut dyn Focusable) {
            self.ids.push(id.cloned());
        }

        fn text_input(
            &mut self,
            _id: Option<&Id>,
            _bounds: Rectangle,
            _state: &mut dyn operation::TextInput,
        ) {
            self.text_inputs.push(self.ids.len().saturating_sub(1));
        }

        fn finish(&self) -> Outcome<()> {
            Outcome::None
        }
    }

    fn stops(
        renderer: &Renderer,
        raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
    ) -> Stops {
        let mut probe = Stops {
            ids: Vec::new(),
            text_inputs: Vec::new(),
        };
        raw.operate(renderer, &mut probe);
        probe
    }

    /// A gallery with several files, so an arrow (if it wrongly moved
    /// the gallery) would have somewhere to move *to* - the same shape
    /// `collection_key_routing.rs`'s own `populated_gallery_app` uses.
    fn app_with_real_non_collection_targets() -> App {
        let mut app = App::new().0;
        app.setup.finished = true;
        app.header.set_similar_pairs_available(true);

        let dir = PathBuf::from("/fixture/dir");
        let mut inner = BTreeMap::new();
        for i in 0..6 {
            inner.insert(format!("f{i}"), format!("f{i}-thumb"));
        }
        let mut outer = BTreeMap::new();
        outer.insert(dir, inner);
        let _ = app.gallery.set_dir_path_thumbnail_path_map(outer, 1.0);
        app
    }

    /// `App::new()` resolves its data locations from `ARAMA_DATA_HOME`
    /// (`arama_env::DATA_HOME_ENV_VAR`) - every other test building a
    /// real `App` points it at a scratch directory first, and this must
    /// too, or it reads/writes the real `$HOME`. Mirrors `app/src/core/
    /// tests.rs`'s own `scratch_data_home` plus the lock/restore dance
    /// every call site there repeats (not reachable from here directly:
    /// that module is a sibling of `update`, not an ancestor).
    fn with_scratch_home<R>(label: &str, body: impl FnOnce(App) -> R) -> R {
        let _guard = crate::core::ARAMA_DATA_HOME_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
        let scratch = std::env::temp_dir().join(format!(
            "arama-native-smoke-{}-real-routing-{label}",
            std::process::id()
        ));
        unsafe {
            std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
        }

        let app = app_with_real_non_collection_targets();
        let result = body(app);

        unsafe {
            match &previous {
                Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
                None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
            }
        }
        let _ = std::fs::remove_dir_all(&scratch);
        result
    }

    enum Target {
        /// A real id - focused the real way, `operation::focusable::
        /// focus(id)`.
        Id(&'static str),
        /// No id - focused by position, `FocusAt`.
        Position(usize),
    }

    /// Builds the real `App::view()`, focuses `target` the real way,
    /// runs the real `find_focused_collection` `Operation` against it,
    /// and returns the `RoutingResult` it reports.
    fn routing_result_with_focus_on(app: &App, target: Target) -> RoutingResult {
        let size = Size::new(1280.0, 720.0);
        let element = app.view();
        let (mut renderer, mut raw) = build(element, size);
        redraw(&mut renderer, &mut raw);

        match target {
            Target::Id(id) => {
                let mut focus_op = focusable::focus::<Message>(Id::from(id));
                raw.operate(
                    &renderer,
                    &mut operation::black_box::<Message, _>(&mut focus_op),
                );
            }
            Target::Position(at) => {
                let mut focus_op = FocusAt {
                    target: at,
                    current: 0,
                    hit: false,
                };
                raw.operate(&renderer, &mut focus_op);
                assert!(focus_op.hit, "stop {at} must exist to focus at all");
            }
        }
        redraw(&mut renderer, &mut raw);

        let mut op = find_focused_collection();
        raw.operate(
            &renderer,
            &mut operation::black_box::<RoutingResult, _>(&mut op),
        );
        match op.finish() {
            Outcome::Some(result) => result,
            other => panic!("find_focused_collection must finish with a result, got {other:?}"),
        }
    }

    /// Where the folder field and the thumbnail-size slider sit in Tab
    /// order, read from the live tree rather than a hardcoded number:
    /// the folder field is the *first* text input (the gallery's own
    /// filter box is a later one), and the slider is the *last* stop of
    /// all (the footer is always the last region on the Explorer page -
    /// nothing in this fixture opens a dialog or a menu, so nothing
    /// after it is possible).
    fn folder_field_and_slider_positions(app: &App) -> (usize, usize) {
        let size = Size::new(1280.0, 720.0);
        let element = app.view();
        let (mut renderer, mut raw) = build(element, size);
        redraw(&mut renderer, &mut raw);
        let found = stops(&renderer, &mut raw);
        let folder_field = *found
            .text_inputs
            .first()
            .expect("the Explorer page must have at least one text input (the folder field)");
        let slider = found.ids.len() - 1;
        (folder_field, slider)
    }

    fn arrow_right() -> (Key, Modifiers) {
        (Key::Named(Named::ArrowRight), Modifiers::empty())
    }

    #[test]
    fn find_focused_collection_reports_none_for_the_similar_pairs_button() {
        with_scratch_home("similar-pairs", |app| {
            let result = routing_result_with_focus_on(
                &app,
                Target::Id(arama_ui_layout::header::Header::SIMILAR_PAIRS_BUTTON_ID),
            );
            assert_eq!(
                result.focused, None,
                "find_focused_collection must report None with the real Similar pairs \
                 button focused - got {:?}",
                result.focused
            );
        });
    }

    #[test]
    fn find_focused_collection_reports_none_for_the_folder_field() {
        with_scratch_home("folder-field", |app| {
            let (folder_field, _slider) = folder_field_and_slider_positions(&app);
            let result = routing_result_with_focus_on(&app, Target::Position(folder_field));
            assert_eq!(
                result.focused, None,
                "find_focused_collection must report None with the real folder field \
                 focused - got {:?}",
                result.focused
            );
        });
    }

    #[test]
    fn find_focused_collection_reports_none_for_the_thumbnail_size_slider() {
        with_scratch_home("slider", |app| {
            let (_folder_field, slider) = folder_field_and_slider_positions(&app);
            let result = routing_result_with_focus_on(&app, Target::Position(slider));
            assert_eq!(
                result.focused, None,
                "find_focused_collection must report None with the real thumbnail-size \
                 slider focused - got {:?}",
                result.focused
            );
        });
    }

    /// The other half of review 202 R10: not only does the real
    /// `Operation` report `None` for each of these three real controls,
    /// but routing an arrow through that real `None` changes no
    /// collection's current item either (the gallery's, since this
    /// fixture gives it several items an errant move could land on).
    #[test]
    fn an_arrow_through_the_real_none_moves_no_collection() {
        for target_label in ["similar-pairs-button", "folder-field", "slider"] {
            with_scratch_home(target_label, |mut app| {
                let before = app.gallery.current_item_path();

                let target = match target_label {
                    "similar-pairs-button" => {
                        Target::Id(arama_ui_layout::header::Header::SIMILAR_PAIRS_BUTTON_ID)
                    }
                    "folder-field" => Target::Position(folder_field_and_slider_positions(&app).0),
                    "slider" => Target::Position(folder_field_and_slider_positions(&app).1),
                    _ => unreachable!(),
                };
                let result = routing_result_with_focus_on(&app, target);
                assert_eq!(
                    result.focused, None,
                    "[{target_label}] sanity: must be None"
                );

                let (key, modifiers) = arrow_right();
                let _ = app.handle_collection_key_routed(result, key, modifiers);

                assert_eq!(
                    app.gallery.current_item_path(),
                    before,
                    "[{target_label}] an arrow routed through a real None focus report must \
                     not move the gallery's current item"
                );
            });
        }
    }

    /// T110 (review 209 round 5 dispatch item 6, R20): the positive
    /// counterpart the three `find_focused_collection_reports_none_*`
    /// tests above never covered - `Gallery::CURRENT_ITEM_ID` has a
    /// real, stable id (same as the *Similar pairs* button above), so
    /// it is focused the same way, by id, against the real `App::
    /// view()`. A real-window session driving `End`/arrow keys through
    /// `wtype` after `Tab`-ing onto this exact cell (confirmed focused
    /// there via a visible focus ring) produced no observable movement
    /// this round - this test exists to settle, with the real
    /// `Operation` rather than a screenshot, whether that is a real
    /// routing gap or a synthetic-input quirk of that harness.
    #[test]
    fn find_focused_collection_reports_gallery_when_its_current_item_has_focus() {
        with_scratch_home("gallery-current-item", |app| {
            let result = routing_result_with_focus_on(&app, Target::Id(Gallery::CURRENT_ITEM_ID));
            assert_eq!(
                result.focused,
                Some(FocusedCollection::Gallery),
                "find_focused_collection must report Gallery with the real current-item \
                 cell focused - got {:?}",
                result.focused
            );
            assert!(
                result.grid_width.is_some(),
                "grid_width must be known once the current item has real focus"
            );
        });
    }

    /// The other half of the above: routing a real arrow key through
    /// that real `Some(FocusedCollection::Gallery)` report must
    /// actually move the gallery's current item, the same assertion
    /// shape as `an_arrow_through_the_real_none_moves_no_collection`
    /// above but for the one target that must move.
    #[test]
    fn an_arrow_through_the_real_gallery_focus_moves_its_current_item() {
        with_scratch_home("gallery-arrow-moves", |mut app| {
            let before = app.gallery.current_item_path();
            let result = routing_result_with_focus_on(&app, Target::Id(Gallery::CURRENT_ITEM_ID));
            assert_eq!(result.focused, Some(FocusedCollection::Gallery));

            let (key, modifiers) = arrow_right();
            let _ = app.handle_collection_key_routed(result, key, modifiers);

            assert_ne!(
                app.gallery.current_item_path(),
                before,
                "an arrow routed through a real Gallery focus report must move the \
                 gallery's current item"
            );
        });
    }
}

// T108 (snora 0.77): Tab/Shift+Tab are no longer a route `route_key`
// decides at all - `render` answers them itself (RFC-161). Before this
// task, `plain_tab_routes_to_traverse`, `shift_tab_also_routes_to_
// traverse` and `ctrl_tab_alt_tab_and_logo_tab_are_not_tab` asserted
// `route_key(&TAB, ..)` was `Some(KeyRoute::Traverse)` for a plain or
// Shift+Tab press and `None` for Ctrl/Alt/Logo+Tab; `KeyRoute::Traverse`
// no longer exists, and there is nothing left to assert here - the one
// remaining case, that Tab (plain or modified) never matches `KeyRoute::
// Zone` either, is covered by `other_keys_route_nowhere` below.

#[test]
fn plain_f6_routes_to_zone_forward() {
    assert_eq!(
        route_key(&F6, Modifiers::empty()),
        Some(KeyRoute::Zone(Cycle::Forward))
    );
}

#[test]
fn shift_f6_routes_to_zone_backward() {
    assert_eq!(
        route_key(&F6, Modifiers::SHIFT),
        Some(KeyRoute::Zone(Cycle::Backward))
    );
}

#[test]
fn other_keys_route_nowhere() {
    assert_eq!(
        route_key(&Key::Named(Named::Enter), Modifiers::empty()),
        None
    );
    assert_eq!(
        route_key(&Key::Named(Named::Escape), Modifiers::empty()),
        None
    );
    assert_eq!(
        route_key(&Key::Character("a".into()), Modifiers::empty()),
        None
    );
}

/// T108 (snora 0.77): Tab and Shift+Tab, plain or modified, now route
/// nowhere through `route_key` at all - the whole `KeyRoute::Traverse`
/// case this used to test (`plain_tab_routes_to_traverse`, `shift_tab_
/// also_routes_to_traverse`, `ctrl_tab_alt_tab_and_logo_tab_are_not_
/// tab`, removed above) is gone, not replaced by a new one: `render`
/// answers Tab itself, so `route_key` has nothing to decide about it.
#[test]
fn tab_never_routes_anywhere() {
    for modifiers in [
        Modifiers::empty(),
        Modifiers::SHIFT,
        Modifiers::CTRL,
        Modifiers::ALT,
        Modifiers::LOGO,
    ] {
        assert_eq!(
            route_key(&TAB, modifiers),
            None,
            "Tab with {modifiers:?} must not route anywhere - render answers it itself"
        );
    }
}

// --- T087 (RFC 054 §3.5, handoff §6.2-§6.6): the pure key-classifying
// halves of this module's collection/context-menu routing. As
// `route_key`'s own tests above: the `Task`-returning halves
// (`handle_key_pressed`'s dispatch, `handle_collection_key_routed`,
// `handle_gallery_context_menu_key_routed`) have no in-process
// replacement - `operate()`'s `Task` is only ever driven by a real,
// running `iced` program (the exact reason Tier 2's F6 test was removed
// under T085, `tests.rs`'s own comment above it explains why in full);
// what is testable in-process is covered here, and the rest by the
// real-window walk (RFC 054 §6, this package's evidence). ---

#[test]
fn arrows_home_end_and_escape_are_collection_navigation_keys() {
    for key in [
        Key::Named(Named::ArrowUp),
        Key::Named(Named::ArrowDown),
        Key::Named(Named::ArrowLeft),
        Key::Named(Named::ArrowRight),
        Key::Named(Named::Home),
        Key::Named(Named::End),
        Key::Named(Named::Escape),
    ] {
        assert!(
            is_collection_navigation_key(&key),
            "{key:?} must be a collection navigation key"
        );
    }
}

#[test]
fn tab_enter_and_character_keys_are_not_collection_navigation_keys() {
    for key in [
        Key::Named(Named::Tab),
        Key::Named(Named::Enter),
        Key::Named(Named::F6),
        Key::Character("a".into()),
    ] {
        assert!(
            !is_collection_navigation_key(&key),
            "{key:?} must not be a collection navigation key"
        );
    }
}

#[test]
fn shift_f10_and_the_menu_key_are_context_menu_keys() {
    assert!(is_context_menu_key(
        &Key::Named(Named::F10),
        Modifiers::SHIFT
    ));
    assert!(is_context_menu_key(
        &Key::Named(Named::ContextMenu),
        Modifiers::empty()
    ));
}

#[test]
fn plain_f10_and_ctrl_or_alt_shift_f10_are_not_context_menu_keys() {
    assert!(
        !is_context_menu_key(&Key::Named(Named::F10), Modifiers::empty()),
        "F10 alone must not open the context menu - only Shift+F10"
    );
    assert!(!is_context_menu_key(
        &Key::Named(Named::F10),
        Modifiers::SHIFT | Modifiers::CTRL
    ));
    assert!(!is_context_menu_key(
        &Key::Named(Named::F10),
        Modifiers::SHIFT | Modifiers::ALT
    ));
}

#[test]
fn gallery_move_for_key_maps_the_arrow_table() {
    use gallery::message::Move;
    let plain = Modifiers::empty();
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowLeft), plain),
        Some(Move::Left)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowRight), plain),
        Some(Move::Right)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowUp), plain),
        Some(Move::Up)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowDown), plain),
        Some(Move::Down)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::Home), plain),
        Some(Move::Home)
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::End), plain),
        Some(Move::End)
    );
}

#[test]
fn gallery_move_for_key_ignores_modified_arrows_and_other_keys() {
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowLeft), Modifiers::CTRL),
        None
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::ArrowLeft), Modifiers::SHIFT),
        None,
        "the gallery has no Shift+arrow meaning of its own"
    );
    assert_eq!(
        gallery_move_for_key(&Key::Named(Named::Escape), Modifiers::empty()),
        None
    );
}

#[test]
fn similar_pairs_move_for_key_maps_only_up_and_down() {
    use similar_pairs_dialog::message::Move;
    let plain = Modifiers::empty();
    assert_eq!(
        similar_pairs_move_for_key(&Key::Named(Named::ArrowUp), plain),
        Some(Move::Up)
    );
    assert_eq!(
        similar_pairs_move_for_key(&Key::Named(Named::ArrowDown), plain),
        Some(Move::Down)
    );
    assert_eq!(
        similar_pairs_move_for_key(&Key::Named(Named::ArrowLeft), plain),
        None,
        "the pairs list is one column - Left/Right have no meaning there"
    );
    assert_eq!(
        similar_pairs_move_for_key(&Key::Named(Named::ArrowUp), Modifiers::CTRL),
        None
    );
}

#[test]
fn media_strip_move_for_key_maps_only_left_and_right() {
    use media_focus_dialog::message::Move;
    let plain = Modifiers::empty();
    assert_eq!(
        media_strip_move_for_key(&Key::Named(Named::ArrowLeft), plain),
        Some(Move::Left)
    );
    assert_eq!(
        media_strip_move_for_key(&Key::Named(Named::ArrowRight), plain),
        Some(Move::Right)
    );
    assert_eq!(
        media_strip_move_for_key(&Key::Named(Named::ArrowUp), plain),
        None,
        "the strip is one row - Up/Down have no meaning there"
    );
    assert_eq!(
        media_strip_move_for_key(&Key::Named(Named::ArrowLeft), Modifiers::ALT),
        None
    );
}
