//! T087 (RFC 054 §3.5, handoff §6.5, §7): the folder tree is wrapped in
//! one `snora::design::control` (`aside::TREE_CONTROL_ID`) so Tab
//! reaches it once - but a row's own click must still reach that row
//! (confirmed below: a plain click goes through the row's own
//! press/release drag machinery, `DirectoryTreeEvent::Drag`, not a
//! `Selected` event directly), never *also* press the wrapper (which
//! would publish `Internal::TreeConfirm`, resolved to `DirectoryTree::
//! handle_key`'s `Enter` binding - a plain click should never also
//! behave as if Enter had just been pressed on whichever row happens
//! to be current). Proven here against the real
//! `App::view()`, using `iced_test::Simulator`'s own `click` (built for
//! exactly this - unlike the `Operation`-only techniques
//! `tab_stop_inventory.rs`/`focus_continuity_after_activation.rs` use,
//! this does not need to drive any `Task` to completion: the click
//! itself is answered synchronously, whatever async loading `Toggled`
//! separately kicks off).
//!
//! **Round 2 (review 207, R1): a plain `"/"` selector is ambiguous, and
//! was the real cause of this test's `got []` failure - not this task's
//! own diff or `mark_alone`'s no-op, both confirmed innocent.** snora's
//! `MarkGlyph::Slash` announces itself to every selector/operation as
//! the literal text `"/"`, the same character a disabled control looked
//! like before the mark replaced it
//! (`snora-interaction-0.74.0/src/em.rs:245`, `("\u{10fd03}", "/")`,
//! told to every `Operation` at `:145` - "so a selector that found it
//! still does"). Proven directly against this exact frame (`App::new()`,
//! no models, aside open) with a diagnostic selector that visited the
//! whole tree instead of stopping at the first match: **three** text
//! candidates answer `"/"`, in this traversal order -
//! 1. `x=143, y=67`: the header's own *Similarity pairs* button
//!    (`Header::SIMILAR_PAIRS_BUTTON_ID`) - disabled because `App::new()`
//!    carries no AI model, so its slash is drawn (words class:
//!    `slash_face.rs`).
//! 2. `x=161, y=112`: the tree's own root row - the one this test wants -
//!    inside the tree control's own bounds (`x=101..680, y=101..142`,
//!    confirmed by printing `TREE_CONTROL_ID`'s own layout in the same
//!    run).
//! 3. `x=1228, y=108`: the gallery filter's own clear button - also
//!    disabled (the gallery is empty in this frame), also drawing a
//!    slash, at the same position its `"✕"` mark would otherwise be.
//!
//! The header renders before the aside in the tree, so the old plain
//! `simulator.click(root_label())` found candidate 1, not candidate 2 -
//! `got []` because clicking a disabled button publishes nothing.
//! [`RootRowInTree`] below fixes this by first locating
//! `TREE_CONTROL_ID`'s own bounds, then matching `"/"` only within them -
//! which neither decoy slash can ever satisfy, since both render well
//! outside the tree. Production is unaffected either way: a real pointer
//! click lands wherever the pointer physically is, never on "the first
//! matching text" - this selector ambiguity is purely a test-harness
//! concern, confirmed by the architect's own review.

use super::*;
use iced_test::Selector;
use iced_test::Simulator;
use iced_test::core::widget::Id;
use iced_test::core::{Event, Rectangle, Size, window};
use iced_test::selector::{Candidate, Target};

/// The root row's own label: `DirectoryTree`'s `render_row`
/// (`iced-swdir-tree-0.9.3/src/directory_tree/view.rs`) falls back to
/// `node.path.display().to_string()` for the root (whose `file_name()`
/// is `None`) - exactly this platform's root (`/` on Unix, `C:\` on
/// Windows), the one row guaranteed to exist and be visible without
/// expanding anything first.
fn root_label() -> String {
    #[cfg(unix)]
    {
        "/".to_string()
    }
    #[cfg(windows)]
    {
        "C:\\".to_string()
    }
}

/// A [`Selector`] that matches a text candidate equal to `label`, but
/// only once it falls inside the folder tree's own wrapper control
/// (`aside::TREE_CONTROL_ID`) - see the module doc comment above for why
/// a plain text match is ambiguous here. Depth-first traversal visits
/// the tree control itself (a `Candidate` carrying `TREE_CONTROL_ID`)
/// before any of its own child rows, so by the time a row's text is
/// seen, `tree_bounds` is already known.
struct RootRowInTree {
    label: String,
    tree_id: Id,
    tree_bounds: Option<Rectangle>,
}

impl RootRowInTree {
    fn new(label: String) -> Self {
        Self {
            label,
            tree_id: Id::from(arama_ui_layout::aside::TREE_CONTROL_ID),
            tree_bounds: None,
        }
    }
}

impl Selector for RootRowInTree {
    type Output = Target;

    fn select(&mut self, candidate: Candidate<'_>) -> Option<Self::Output> {
        if candidate.id() == Some(&self.tree_id) {
            self.tree_bounds = Some(candidate.bounds());
            return None;
        }

        let Candidate::Text {
            bounds, content, ..
        } = candidate.clone()
        else {
            return None;
        };
        if content != self.label {
            return None;
        }

        let tree_bounds = self.tree_bounds?;
        let inside = bounds.x >= tree_bounds.x
            && bounds.y >= tree_bounds.y
            && bounds.x + bounds.width <= tree_bounds.x + tree_bounds.width
            && bounds.y + bounds.height <= tree_bounds.y + tree_bounds.height;

        inside.then(|| Target::from(candidate))
    }

    fn description(&self) -> String {
        format!(
            "text == {:?} inside the folder tree's own control (TREE_CONTROL_ID)",
            self.label
        )
    }
}

#[test]
fn clicking_the_root_row_selects_it_without_pressing_the_tree_wrapper() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("t087-tree-row-click");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    app.aside_open = true;

    let element = app.view();
    let mut simulator: Simulator<Message> =
        Simulator::with_size(App::settings(), Size::new(1280.0, 720.0), element);
    // Layout must run before `click`'s own `find` sees real bounds -
    // the same reason `tab_stop_inventory.rs`'s `tab_order` redraws once
    // first.
    let _ = simulator.simulate([Event::Window(window::Event::RedrawRequested(
        iced_test::core::time::Instant::now(),
    ))]);

    simulator.click(RootRowInTree::new(root_label())).expect(
        "the root row's own label must be found, inside the tree control's own \
                 bounds, and clickable",
    );

    let messages: Vec<Message> = simulator.into_messages().collect();
    eprintln!("=== click on root row -> {messages:?} ===");

    assert!(
        messages.iter().any(|m| matches!(
            m,
            Message::AsideMessage(arama_ui_layout::aside::message::Message::Internal(
                arama_ui_layout::aside::message::Internal::TreeEvent(_)
            ))
        )),
        "clicking the root row must still publish its own `TreeEvent` (a plain click, \
         confirmed by running this test, goes through the row's press/release drag \
         machinery - `Drag(Pressed)`/`Drag(Released)` - not a `Selected` event directly; \
         either way, this is the row's own event reaching the real `App`) - got {messages:?}"
    );
    assert!(
        !messages.iter().any(|m| matches!(
            m,
            Message::AsideMessage(arama_ui_layout::aside::message::Message::Internal(
                arama_ui_layout::aside::message::Internal::TreeConfirm
            ))
        )),
        "a row's own click must never also press the wrapping control - got {messages:?}"
    );

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
