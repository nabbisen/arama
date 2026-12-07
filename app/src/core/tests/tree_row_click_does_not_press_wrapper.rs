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

use super::*;
use iced_test::Simulator;
use iced_test::core::{Event, Size, window};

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

    simulator
        .click(root_label())
        .expect("the root row's own label must be found and clickable");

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
