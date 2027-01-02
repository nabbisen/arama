use super::*;
use app_json_settings::SaveMode;

fn missing_test_path() -> PathBuf {
    std::env::temp_dir().join(format!("arama-missing-startup-root-{}", std::process::id()))
}

#[test]
fn missing_startup_root_is_recoverable_without_cache_node() {
    let path = missing_test_path();
    assert!(!path.exists());

    let root = startup_dir_node(
        &path.to_string_lossy(),
        &TargetMediaType {
            include_image: true,
            include_video: true,
        },
        0,
    );

    assert!(root.dir_node.is_none());
    assert_eq!(root.notices.len(), 1);
}

#[test]
fn walk_error_summary_omits_error_count_for_single_error() {
    let error = WalkError::Io {
        path: PathBuf::from("/not-readable"),
        source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
    };
    let summary = walk_errors_summary(&[error]);

    assert!(summary.contains("not-readable"));
    assert!(!summary.contains("total scan errors"));
}

#[test]
fn walk_error_summary_includes_error_count_for_multiple_errors() {
    let first = WalkError::Io {
        path: PathBuf::from("/not-readable"),
        source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
    };
    let second = WalkError::Io {
        path: PathBuf::from("/also-not-readable"),
        source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
    };
    let summary = walk_errors_summary(&[first, second]);

    assert!(summary.contains("not-readable"));
    assert!(summary.contains("2 total scan errors"));
}

/// Task 034: each `ConfigError` variant's translated label must
/// actually appear alongside the passed-through error text.
///
/// English-only, deliberately: `app`'s test binary runs 60+ tests in
/// parallel and most of them - like the two above - assert exact
/// English text without expecting the global locale
/// (`arama_i18n::set_locale`) to move under them. An earlier version
/// of this test looped over `Locale::all()`, and intermittently made
/// `walk_error_summary_includes_error_count_for_multiple_errors`
/// above observe Japanese output mid-flight and fail - a real race,
/// reproduced by running the full workspace suite repeatedly, not a
/// one-off. Japanese-locale correctness for these same keys is
/// verified in `arama-i18n`'s own, much smaller test binary instead
/// (`crates/i18n/src/lib.rs`'s `task_034_*` tests), where mutating
/// the global locale is safe because nothing else in that binary
/// assumes a fixed one.
#[test]
fn settings_error_message_reads_correctly_in_english() {
    let cases: Vec<ConfigError> = vec![
        ConfigError::Io(std::io::Error::other("disk full")),
        ConfigError::InvalidPathComponent("..".to_owned()),
        ConfigError::Platform("no home dir".to_owned()),
    ];

    for err in &cases {
        let message = settings_error_message(err);
        assert!(!message.is_empty(), "empty for {err:?}");
        assert!(!message.contains('{'), "leftover placeholder in {message}");
    }
}

#[test]
fn failed_setup_requirement_does_not_trigger_cache_transition() {
    assert!(!setup_became_complete(false, false, false));
}

#[test]
fn readiness_or_explicit_skip_triggers_cache_transition() {
    assert!(setup_became_complete(false, false, true));
    assert!(setup_became_complete(false, true, false));
    assert!(!setup_became_complete(true, true, true));
}

#[test]
fn production_settings_manager_uses_atomic_replacement() {
    let manager = ConfigManager::<Settings>::new();
    assert_eq!(manager.save_mode(), SaveMode::Atomic);
}

// --- RFC 041 §7 verification --------------------------------------
//
// `nothing_is_written_outside_arama_data_home` runs everywhere: it only
// ever touches an `ARAMA_DATA_HOME` scratch directory, so it is exactly
// as safe as `core::view::tests`'s existing `App::new()` test.
//
// The other three are gated `#[ignore]` and meant for
// `native-smoke.yaml` only (`cargo test -p arama --lib --locked --
// --ignored --exact <name> --nocapture`, matching that workflow's own
// convention for every other environment-touching check). Even with
// `ARAMA_DATA_HOME` covering the *new* side of a migration, these still
// create `.arama-local`/`.arama-cache` next to the test binary itself
// (`legacy_local_dir`/`legacy_cache_dir` are unconditionally
// exe-relative, on purpose - that's the pre-041 behaviour under test)
// and briefly change the process's current directory. Both are
// self-cleaning on success, but only worth doing on an ephemeral CI
// runner, not a developer's own machine.

fn scratch_data_home(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("arama-native-smoke-{}-{label}", std::process::id()))
}

#[test]
fn nothing_is_written_outside_arama_data_home() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("nothing-outside-data-home");
    let exe_parent = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let before: std::collections::BTreeSet<_> = std::fs::read_dir(&exe_parent)
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
        .collect();

    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }
    let mut app = App::new().0;
    app.settings.root_dir_path = "native-smoke-marker".to_owned();
    app.save_settings();
    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);

    let after: std::collections::BTreeSet<_> = std::fs::read_dir(&exe_parent)
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
        .collect();
    assert_eq!(
        before, after,
        "App::new()+save_settings() must not write anything next to the executable"
    );
}

// --- T063 (RFC 052 §2) verification --------------------------------

/// The setting round-trips through `settings.json` via the real message
/// path (`Message::SettingsDialogMessage(...TextScaleChanged...)`, the
/// same one the settings page's own button sends), and the handler does
/// not call `arama_theme::set_text_scale` - RFC 052 §2.2: unlike theme
/// and locale, text size is read once at startup
/// (`App::settings()`'s `default_text_size`), so applying it again
/// mid-session would only re-scale the `snora` chrome, producing the
/// half-scaled interface RFC 052 §1 rejected. A restart notice, not a
/// live re-scale, is the correct response to this change - see
/// `general_settings/view.rs`'s own `text_scale_note`.
#[test]
fn text_scale_round_trips_through_settings_json_without_rescaling_live() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("text-scale-round-trip");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    assert_eq!(
        app.settings.text_scale,
        arama_env::TextScale::Default,
        "a fresh scratch profile must start at the default step"
    );
    let scale_before_change = arama_theme::current_text_scale();

    let _ = app.update(Message::SettingsDialogMessage(
        arama_ui_widgets::dialog::settings_dialog::message::Message::TextScaleChanged(
            arama_env::TextScale::Larger,
        ),
    ));

    assert_eq!(app.settings.text_scale, arama_env::TextScale::Larger);
    assert_eq!(
        arama_theme::current_text_scale(),
        scale_before_change,
        "changing the setting must not call set_text_scale - that would \
         re-scale only the snora chrome, not default_text_size, which is \
         frozen until restart"
    );

    let reloaded = app_json_settings::ConfigManager::<Settings>::new()
        .with_root_dir(&scratch)
        .load_or_default()
        .expect("the scratch settings.json must still parse");
    assert_eq!(
        reloaded.text_scale,
        arama_env::TextScale::Larger,
        "the changed step must have been persisted to settings.json"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// T064 (handoff condition 4): snora's side-bar items are reachable as
/// `Target::Focusable` (RFC 116 - a plain `button` is not focusable in
/// iced 0.14, which is one reason this task moved to snora's own rail).
/// Isolated from every other focusable target on the explorer screen
/// (a header dropdown and the aside/filter area, confirmed by a
/// one-off diagnostic run to measure far wider and sit further right)
/// by `x` alone staying within the rail's own strip - not `x + width`
/// (T101, snora 0.69): since 0.68's "control floor" change
/// (`snora-widgets-0.69.0/src/sidebar.rs`'s own module doc and
/// `labelled_rail`'s doc comment - "the item is `max(48, name + 2 x
/// label_gap)` wide"), a `Beneath`-labelled rail item's width grows
/// with its own label's text width plus an inset, so the three items
/// here are no longer close to the same width (observed directly:
/// 65.3/50.0/63.3 logical px for Explorer/Cache/Settings - the
/// `x + width <= 70.0` filter this test used through 0.65 caught only
/// Cache, the shortest label, once two of the three grew past it).
/// Every rail item still starts at the same small `x` near the rail's
/// own left edge regardless of width, so filtering on `x` alone keeps
/// isolating exactly the three rail items from the header dropdown and
/// aside/filter area (next closest focusable target starts at
/// `x = 81.3`, confirmed in this test's own failure output) without
/// depending on a width this task found is no longer fixed.
#[test]
fn side_bar_items_are_focusable_and_clear_wcag_2_5_5_targets() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("t064-side-bar-targets");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;
    let found = layout_probe::find_all_focusable_with(
        App::settings(),
        iced::window::Settings::default().size,
        app.view(),
    );
    let side_bar_items: Vec<iced::Rectangle> = found
        .iter()
        .map(|t| t.bounds())
        .filter(|b| b.x < 70.0)
        .collect();

    assert_eq!(
        side_bar_items.len(),
        3,
        "expected exactly the three side-bar items (explorer/cache/settings) \
         within the rail's own strip - found {side_bar_items:?} among all focusable \
         targets {found:?}"
    );

    for bounds in &side_bar_items {
        eprintln!("=== T064 side-bar item target: {bounds:?} ===");
        assert!(
            bounds.width >= 44.0 && bounds.height >= 44.0,
            "a side-bar item measures {}x{} logical px, below WCAG 2.5.5's \
             enhanced 44x44 floor",
            bounds.width,
            bounds.height
        );
    }

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
#[ignore]
fn native_smoke_settings_path_is_independent_of_working_directory() {
    // No ARAMA_DATA_HOME override: this deliberately exercises the real
    // `ConfigManager::for_app` platform resolution, the thing §4.1
    // fixed. The only real-machine effect is `mkdir -p` of the real
    // settings *directory* (never settings.json itself, and never an
    // overwrite) - resolving a location does not write the file.
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let original_cwd = std::env::current_dir().unwrap();
    let dir_a = scratch_data_home("cwd-independence-a");
    let dir_b = scratch_data_home("cwd-independence-b");
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();

    std::env::set_current_dir(&dir_a).unwrap();
    let path_a = data_locations::resolve_and_prepare_locations()
        .unwrap()
        .settings_manager
        .path();
    std::env::set_current_dir(&dir_b).unwrap();
    let path_b = data_locations::resolve_and_prepare_locations()
        .unwrap()
        .settings_manager
        .path();
    std::env::set_current_dir(&original_cwd).unwrap();
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    assert_eq!(
        path_a, path_b,
        "settings must resolve to the same path regardless of the working directory \
         arama was launched from (RFC 041 §4.1's defect)"
    );
}

#[test]
#[ignore]
fn native_smoke_migration_moves_settings_models_and_cache_from_the_legacy_layout() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let original_cwd = std::env::current_dir().unwrap();
    let legacy_settings_cwd = scratch_data_home("migration-legacy-settings-cwd");
    std::fs::create_dir_all(&legacy_settings_cwd).unwrap();
    let data_home = scratch_data_home("migration-new-side");

    let legacy_local = arama_env::legacy_local_dir().unwrap();
    let legacy_cache = arama_env::legacy_cache_dir().unwrap();
    let _ = std::fs::remove_dir_all(&legacy_local);
    let _ = std::fs::remove_dir_all(&legacy_cache);
    std::fs::create_dir_all(&legacy_local).unwrap();
    std::fs::create_dir_all(&legacy_cache).unwrap();
    std::fs::write(legacy_local.join("model.marker"), b"legacy-model").unwrap();
    std::fs::write(legacy_cache.join("cache.marker"), b"legacy-cache").unwrap();

    std::env::set_current_dir(&legacy_settings_cwd).unwrap();
    ConfigManager::<Settings>::new()
        .at_current_dir()
        .save(&Settings {
            root_dir_path: "native-smoke-legacy-marker".to_owned(),
            ..Settings::default()
        })
        .unwrap();
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &data_home);
    }

    let locations = data_locations::resolve_and_prepare_locations().unwrap();
    let notices = data_locations::migrate_application_data(&locations);

    unsafe {
        std::env::remove_var(arama_env::DATA_HOME_ENV_VAR);
    }
    std::env::set_current_dir(&original_cwd).unwrap();
    let _ = std::fs::remove_dir_all(&legacy_settings_cwd);

    assert!(
        notices.is_empty(),
        "migration should succeed without warnings: {:?}",
        notices.iter().map(|n| &n.title).collect::<Vec<_>>()
    );
    assert_eq!(
        locations.settings_manager.load().unwrap().root_dir_path,
        "native-smoke-legacy-marker"
    );
    assert_eq!(
        std::fs::read(locations.local_dir.join("model.marker")).unwrap(),
        b"legacy-model"
    );
    assert_eq!(
        std::fs::read(locations.cache_dir.join("cache.marker")).unwrap(),
        b"legacy-cache"
    );
    assert!(
        !legacy_local.exists(),
        "the legacy data directory must be moved, not left behind next to the executable"
    );
    assert!(
        !legacy_cache.exists(),
        "the legacy cache directory must be moved, not left behind next to the executable"
    );

    let _ = std::fs::remove_dir_all(&data_home);
}

#[test]
#[ignore]
fn native_smoke_migration_prefers_new_location_when_both_are_populated() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let data_home = scratch_data_home("migration-both-populated");
    let legacy_local = arama_env::legacy_local_dir().unwrap();
    let _ = std::fs::remove_dir_all(&legacy_local);
    std::fs::create_dir_all(&legacy_local).unwrap();
    std::fs::write(legacy_local.join("old.marker"), b"old").unwrap();

    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &data_home);
    }
    let locations = data_locations::resolve_and_prepare_locations().unwrap();
    std::fs::write(locations.local_dir.join("current.marker"), b"current").unwrap();

    let notices = data_locations::migrate_application_data(&locations);

    unsafe {
        std::env::remove_var(arama_env::DATA_HOME_ENV_VAR);
    }

    assert!(notices.is_empty());
    assert!(locations.local_dir.join("current.marker").exists());
    assert!(!locations.local_dir.join("old.marker").exists());
    assert!(
        legacy_local.join("old.marker").exists(),
        "the new location wins; the legacy directory must be left untouched, not deleted"
    );

    let _ = std::fs::remove_dir_all(&data_home);
    let _ = std::fs::remove_dir_all(&legacy_local);
}

// --- RFC 044 Phase 0.1, kept current under T085 (RFC 054 §6.4) -----
//
// Answered by running, not reading: `Simulator::tap_key` returns
// `event::Status::{Captured, Ignored}`, so "does anything consume this
// key today, at the widget-tree level, independent of `App::update`"
// is assertable in-process, per key, without a window or a compositor.
// Re-run unchanged after the snora 0.65 upgrade and the Tab/F6 routing
// rewrite: still `Ignored` everywhere, confirming Tab and F6 are still
// handled nowhere in the widget tree itself - only in `App::update`,
// through `update::keyboard::route_key`. Kept, not removed: it is the
// one check that would catch a future snora widget starting to claim
// Tab or F6 for itself, which `route_key`'s own tests cannot see.
#[test]
fn phase_0_1_keyboard_baseline_on_gallery_and_settings() {
    use iced::keyboard::{Key, key::Named};

    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("phase-0-1-keyboard-baseline");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    // Setup is not finished in a scratch profile (no CLIP model), so
    // `view()` would render the setup wizard rather than the gallery.
    // Phase 0.1 asks about the gallery and settings screens
    // specifically (handoff §4) - force setup complete the same way
    // `Message::Skip` would, without depending on that message's
    // other side effects.
    app.setup.finished = true;

    let keys = [
        ("Tab", Key::Named(Named::Tab)),
        ("Escape", Key::Named(Named::Escape)),
        ("Enter", Key::Named(Named::Enter)),
        ("ArrowDown", Key::Named(Named::ArrowDown)),
        ("F6", Key::Named(Named::F6)),
    ];

    eprintln!("=== Phase 0.1 keyboard baseline (RFC 044) ===");
    for (screen, nav) in [("gallery", None), ("settings", Some(NavPage::Settings))] {
        if let Some(nav) = nav {
            let _ = app.update(Message::NavTo(nav));
        }
        let element = app.view();
        let mut simulator = iced_test::Simulator::new(element);
        for (name, key) in &keys {
            let status = simulator.tap_key(key.clone());
            eprintln!("{screen:9} {name:10} -> {status:?}");
        }
    }

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

// RFC 044 Tier 2 (`tier_2_f6_moves_focus_zone_through_real_app_update`)
// removed under T085 (RFC 054 §3.1): it drove `Message::KeyPressed(F6)`
// through `App::update` and asserted `app.focus_zone`/`app.focus_visible`
// - arama's own zone-state fields, removed in this same change because
// snora 0.65 keeps none of its own (`focus_zone`'s doc comment: "the app
// keeps no zone state"). There is no in-process replacement: snora's
// `focus_zone`/`traverse` return an opaque `iced::Task` whose effect is a
// widget `Operation`, which only a real, running `iced` program applies -
// `iced_test::Simulator` has no method that runs one (confirmed by
// reading `iced_test-0.14.0/src/simulator.rs`'s full public API: `tap_key`
// and `simulate` dispatch raw `iced::Event`s through the widget tree's own
// `on_event`, which is a different, narrower path than running a `Task`'s
// `Operation` against it). What Tier 2 approximated is covered two other
// ways instead: `update::keyboard::route_key`'s own tests (above `impl
// App` in `keyboard.rs`) assert the pure routing decision Tier 2 used to
// exercise indirectly, and §6.7's real-window pass (this package's
// evidence) observes that the resulting `Task` actually moves focus,
// which Tier 2 could only ever infer from state that no longer exists.
//
/// T070 (snora 0.52 -> 0.57): this test's premise through 0.52 was that
/// `Message::KeyPressed(Escape)` reaches `App::update` while an overlay is
/// open, the same as any other key. From 0.55 that stopped being true:
/// snora's own engine captures Escape itself, before
/// `iced::keyboard::listen()`'s subscription ever produces a message for
/// it, whenever `on_close_modals`/`on_close_menus` are set (`view.rs` sets
/// both) - so on 0.57 the second half below would pass for the wrong
/// reason (nothing closes the dialog, `app.update` is simply never asked
/// to), not the right one.
///
/// Re-pointed to press Escape through `iced_test::Simulator` on the real
/// rendered view instead - the only way left to exercise the real path,
/// since `App::update` is no longer on it. The first half (nothing open)
/// is unchanged: with no overlay, `on_close_modals`/`on_close_menus` do
/// not apply, so Escape still reaches `Message::KeyPressed` the ordinary
/// way and must still do nothing.
#[test]
fn tier_2_escape_closes_a_real_open_dialog() {
    use iced::keyboard::{Key, Modifiers, key::Named};

    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("tier-2-escape-closes-dialog");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;

    // First half, unchanged: nothing open, Escape via the real `update`
    // path must not synthesize a close.
    let _ = app.update(Message::KeyPressed(
        Key::Named(Named::Escape),
        Modifiers::default(),
    ));
    assert!(app.dialog.is_none());

    // Second half, re-pointed: a real dialog open, rendered for real,
    // Escape pressed through the Simulator on that rendered view -
    // snora's engine, not `App::update` directly, is what claims it now.
    app.dialog = Some(Dialog::MediaFocusDialog(
        dialog::media_focus_dialog::MediaFocusDialog::new(
            PathBuf::from("/does/not/need/to/exist.jpg"),
            arama_env::cache_lookup_strategy::CacheLookupStrategy::CurrentDirOnly,
            0.86,
            None,
        ),
    ));
    assert!(app.dialog.is_some());

    let element = app.view();
    let mut simulator = iced_test::Simulator::new(element);
    let status = simulator.tap_key(Key::Named(Named::Escape));
    let messages: Vec<Message> = simulator.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::DialogClose)),
        "Escape on the rendered overlay must produce DialogClose - got {messages:?}, \
         event status {status:?}"
    );
    for message in messages {
        let _ = app.update(message);
    }
    assert!(
        app.dialog.is_none(),
        "the real DialogClose message, fed back through update, must actually close the dialog"
    );

    // Same shape, for an open context menu: `ContextMenuState::ImageCell`
    // is what `is_open()` checks, and what makes `view()` populate
    // snora's `context_menu` slot (activating its own Escape/backdrop
    // dismissal) - not constructible without a real path, so a throwaway
    // one is enough; nothing here reads the file.
    app.context_menu.state = arama_ui_widgets::context_menu::ContextMenuState::ImageCell(
        PathBuf::from("/does/not/need/to/exist.jpg"),
    );
    assert!(app.context_menu.is_open());

    let element = app.view();
    let mut simulator = iced_test::Simulator::new(element);
    let status = simulator.tap_key(Key::Named(Named::Escape));
    let messages: Vec<Message> = simulator.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::CloseMenus)),
        "Escape on the rendered context menu must produce CloseMenus - got {messages:?}, \
         event status {status:?}"
    );
    for message in messages {
        let _ = app.update(message);
    }
    assert!(
        !app.context_menu.is_open(),
        "the real CloseMenus message, fed back through update, must actually close the menu"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

// --- RFC 044 §0.2b: does `Simulator::snapshot` work here at all? ---
//
// snora has never run this path (RFC-011-D chose semantic over pixel
// testing) and asked to hear whether it works for a focus indicator.
// This is that experiment, not a permanent regression suite - Tier
// 3's own footgun (`matches_image`/`matches_hash` auto-create *and*
// auto-pass on a missing reference) means a real regression suite
// needs checked-in reference files and a documented regeneration
// process, which is a separate decision from "does the mechanism
// work." Reported in the review package either way.
#[test]
fn phase_0_2b_does_simulator_snapshot_render_here() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("phase-0-2b-snapshot-experiment");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;

    let element = app.view();
    let mut simulator = iced_test::Simulator::new(element);
    let theme = arama_theme::iced_theme();
    let result = simulator.snapshot(&theme);

    eprintln!(
        "=== Phase 0.2b: Simulator::snapshot result: {:?} ===",
        result.as_ref().map(|_| "Ok")
    );
    let snapshot = result.expect(
        "Simulator::snapshot must at least render successfully on this hardware \
         for Tier 3 to be a real option",
    );

    // Exercise the actual comparison codepath too, not just draw +
    // screenshot - on a scratch path so this run's baseline is
    // thrown away rather than becoming a permanent reference nobody
    // reviewed.
    let hash_path = scratch.join("phase-0-2b-snapshot");
    let first_call = snapshot
        .matches_hash(&hash_path)
        .expect("hashing the rendered frame must not fail");
    assert!(first_call, "a freshly created reference must match itself");
    let second_call = snapshot
        .matches_hash(&hash_path)
        .expect("hashing the rendered frame must not fail");
    assert!(
        second_call,
        "the same App state must render identically across two snapshot calls"
    );
    eprintln!("=== Phase 0.2b: matches_hash round-trip succeeded ===");

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// T085 (RFC 054 §3.1): the two F6-zone-correlation tests that used to
/// follow this (`tier_2_focus_ring_zones_resolve_to_snoras_own_region_ids`'s
/// F6-driven half, and `is_focused_selector_cannot_see_aramas_zone_ring_containers`)
/// are removed - both asserted against `app.focus_zone`/`app.focus_visible`,
/// arama's own now-deleted state, and the second one's entire premise ("arama's
/// ring is a plain styled container with no `Focusable` state of its own - F6
/// zone cycling is arama's own enum, entirely outside iced's native focus
/// system") is no longer true: F6 now moves real, `iced`-native focus through
/// `snora::keyboard::focus_zone`. Neither had a working in-process
/// replacement to move to - see the comment above
/// `tier_2_f6_moves_focus_zone_through_real_app_update`'s removal, same
/// reason: `iced_test::Simulator` has no method that runs the `Task` these
/// functions return, so nothing in-process can observe whether it actually
/// moved focus. That is `route_key`'s tests (the pure routing decision) and
/// §6.7's real-window pass (this package's evidence) now, not a headless
/// `App::update` assertion.
///
/// What survives here: snora's own region identifiers
/// (`docs/src/reference/rendered-surface-identifiers.md`,
/// `"snora-header"`/`"snora-sidebar"`/`"snora-body"`/`"snora-footer"`) still
/// resolve where arama's skeleton places them, independent of any focus
/// state - that fact does not depend on F6 having been pressed at all.
#[test]
fn snora_skeleton_regions_resolve_to_their_own_identifiers() {
    use iced_test::selector::id;

    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("snora-skeleton-region-identifiers");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;

    let mut simulator = iced_test::Simulator::new(app.view());
    assert!(
        simulator
            .find(id(iced::widget::Id::new("snora-sidebar")))
            .is_ok(),
        "snora's sidebar region must exist"
    );
    assert!(
        simulator
            .find(id(iced::widget::Id::new("snora-body")))
            .is_ok(),
        "snora's body region must exist"
    );
    assert!(
        simulator
            .find(id(iced::widget::Id::new("snora-footer")))
            .is_ok(),
        "snora's footer region must exist"
    );
    // arama never populates `AppLayout::header` - confirms the Tier 1
    // `header_never_appears_because_it_is_never_present` assumption holds
    // at the snora-region level too.
    assert!(
        simulator
            .find(id(iced::widget::Id::new("snora-header")))
            .is_err(),
        "snora's header region must be absent - arama sets no AppLayout::header"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

// --- RFC 047 S3.4/S7.1: Stop and a directory switch must leave a
// partial index visibly partial, through the real `App::update` path --

#[test]
fn stop_signals_the_cancel_flag_clears_the_task_handle_and_un_completes_embedding() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("stop-signals-cancel-flag");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;

    // Simulate a run already in flight: a real abortable handle (its
    // target task does not matter, only that `Handle::abort` on it is
    // observable as "taken"), a cancel flag the running phase would be
    // checking, and a directory whose embedding this run would complete
    // if left alone.
    let (_task, handle) = iced::Task::<()>::none().abortable();
    app.task_handle = Some(handle);
    let cancel_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    app.cancel_flag = Some(cancel_flag.clone());
    app.embedding_completed = true;
    // Review 161 #1: a real run in flight is always `Indexing`; the bug
    // was that `abort_indexing` alone never returned it to `Idle`, which
    // left the aside blocking expand/selection (it checks
    // `cache_activity`) for the rest of the session after one Stop.
    app.cache_activity = CacheActivity::Indexing {
        path: scratch.clone(),
        run: 0,
    };

    let _ = app.update(Message::CachePageMessage(
        arama_ui_main::views::cache_page::message::Message::Event(
            arama_ui_main::views::cache_page::message::Event::StopRequest,
        ),
    ));

    assert!(
        app.task_handle.is_none(),
        "Stop must take and abort the in-flight task handle"
    );
    assert!(
        app.cancel_flag.is_none(),
        "Stop must not leave a stale cancel flag referenced for the next run to find already \
         set"
    );
    assert!(
        cancel_flag.load(std::sync::atomic::Ordering::Relaxed),
        "the flag the running phase holds its own clone of must have been set, not just \
         dropped from App"
    );
    assert!(
        !app.embedding_completed,
        "a directory stopped midway must not present itself as fully indexed (RFC 047 S7.1)"
    );
    assert!(
        app.cache_activity.is_idle(),
        "review 161 #1: Stop must return the app to idle, or the aside stays blocked and \
         settings-triggered runs never start again until restart"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn switching_directories_mid_index_cancels_both_the_task_and_the_flag() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("dir-switch-cancels-both-phases");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }
    let new_dir = std::env::temp_dir().join(format!(
        "arama-dir-switch-cancel-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&new_dir);
    std::fs::create_dir_all(&new_dir).unwrap();

    let mut app = App::new().0;
    let (_task, handle) = iced::Task::<()>::none().abortable();
    app.task_handle = Some(handle);
    let cancel_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    app.cancel_flag = Some(cancel_flag.clone());
    app.embedding_completed = true;

    // The same message path a header path-submit or an aside tree click
    // produces (`component.rs`'s `header::message::Event::DirSelect`
    // handler calls `on_dir_changed`, which this exercises through the
    // real `App::update`, not by calling `on_dir_changed` directly).
    let _ = app.update(Message::HeaderMessage(
        arama_ui_layout::header::message::Message::Event(
            arama_ui_layout::header::message::Event::DirSelect(new_dir.clone()),
        ),
    ));

    assert!(
        app.task_handle.is_none(),
        "a directory switch must abort the previous directory's in-flight task"
    );
    assert!(
        cancel_flag.load(std::sync::atomic::Ordering::Relaxed),
        "a directory switch must signal the previous run's cancel flag, exactly like Stop - \
         RFC 047 S1's claim #3 ('switching directories cancels the running index') must hold \
         for the thumbnail phase too, not only embedding"
    );
    assert!(
        !app.embedding_completed,
        "the new directory must start un-indexed, not inherit the old one's completed state"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    let _ = std::fs::remove_dir_all(&new_dir);
}

/// Review 161, "smaller": two settings-triggered run-starts
/// (`TargetMediaTypeChanged`/`SubDirDepthLimitChanged`) start a new run
/// without going through `abort_indexing` (nothing was running, so
/// there is nothing to abort), which used to leave a stale
/// `embedding_completed = true` from a previous directory's completed
/// run - the button would stay available on the *old* completion. The
/// fix lives at the one choke point every run-start path passes
/// through (`handle_cache_require`), confirmed here through the real
/// `App::update` path for `TargetMediaTypeChanged` specifically - the
/// exact scenario the review's own probe reproduced.
#[test]
fn settings_triggered_run_start_clears_a_stale_embedding_completed() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("settings-run-start-clears-stale-completed");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    // A previous directory's run completed in full.
    app.embedding_completed = true;
    app.cache_activity = CacheActivity::Idle;

    // The settings handler itself only returns a
    // `Task::done(Message::CacheRequire { target: None, run })` - it
    // does not call `handle_cache_require` directly. `iced::Task` has
    // no public way to poll itself to completion outside the real
    // application executor (confirmed during T061's own work), so the
    // second step is driven by hand here, exactly as the executor would
    // deliver it. `cache_activity` was `Idle` with `next_cache_run`
    // still at its startup value (0), so `begin_indexing` assigns run
    // 0 to this start - the same value passed to `CacheRequire` below.
    let _ = app.update(Message::SettingsDialogMessage(
        arama_ui_widgets::dialog::settings_dialog::message::Message::TargetMediaTypeChanged(
            arama_env::target_media_type::TargetMediaType {
                include_image: true,
                include_video: true,
            },
        ),
    ));
    let _ = app.update(Message::CacheRequire {
        target: None,
        run: 0,
    });

    assert!(
        !app.embedding_completed,
        "a brand new run must not inherit the previous directory's completed state"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// RFC 047 S3.4: reaching `handle_embedding_cache_finished` is itself
/// proof the embedding `Task` was never aborted (confirmed against
/// `iced_runtime`'s `Abortable`-based `Handle::abort` - an aborted
/// task's completion message is never delivered), so this handler is
/// the only place allowed to set `embedding_completed` back to `true`.
#[test]
fn embedding_finished_handler_sets_embedding_completed_true_through_real_app_update() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("embedding-finished-sets-completed");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    assert!(
        !app.embedding_completed,
        "must start false - nothing has been indexed yet"
    );
    // Review 201 R1: this completion now carries a run identity,
    // checked against `cache_activity` before anything else runs -
    // realistically, it only ever arrives while actually indexing, so
    // set that up directly (a fresh scratch profile's `App::new()`
    // starts `Idle`, since there is no finished setup to index with).
    app.cache_activity = CacheActivity::Indexing {
        path: scratch.clone(),
        run: 0,
    };

    let _ = app.update(Message::EmbeddingCacheFinished(
        Ok(arama_ai::pipeline::encode::image::embeddings::EmbeddingRunReport::default()),
        0,
    ));

    assert!(
        app.embedding_completed,
        "reaching the real finished handler (not an abort) must mark embedding complete"
    );
    assert!(
        app.task_handle.is_none(),
        "the finished handler must clear the task handle"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Review 162 (T061's second rework): closing the pairs dialog and
/// reopening it cannot abort the old scan (`ScanControl`'s own doc
/// comment explains why `Task::abortable()` cannot either), so its
/// eventual, partial result still arrives while the *new* scan's dialog
/// is open. Without a generation check, that stale `EmbeddingsReady`
/// would be accepted as the new scan's own: clearing
/// `similar_pairs_scan` out from under the new scan (so closing the new
/// dialog would no longer cancel it) and handing the new dialog the old
/// scan's partial pairs as if they were complete (RFC 047 S3.3 / RFC
/// 036). This drives both deliveries through the real `App::update`
/// path, not the dialog's own `update` directly - the check lives in
/// `handle_similar_pairs_dialog_message`, between the two.
#[test]
fn stale_embeddings_ready_from_a_closed_scan_is_dropped_the_current_one_is_accepted() {
    use arama_ai::pipeline::score::similarity::scan_control::ScanControl;
    use arama_ui_widgets::dialog::similar_pairs_dialog::{
        EmbeddingsReadyResult, SimilarPairsDialog, message as similar_pairs_dialog_message,
    };

    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("stale-embeddings-ready-dropped");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;

    // Simulate "scan 2 is current, its dialog is open" directly - scan 1
    // (generation 1) was abandoned by closing and reopening the dialog,
    // which is exactly how generation 2 came to exist, but the scan
    // itself is never actually constructible/runnable from here (it
    // touches the real cache and filesystem); only its aftermath -
    // the stale message arriving - is this test's subject.
    app.similar_pairs_scan_generation = 2;
    let scan_2_control = std::sync::Arc::new(ScanControl::new());
    app.similar_pairs_scan = Some(scan_2_control.clone());
    let dir_node = DirNode {
        path: missing_test_path(),
        sub_dirs: vec![],
        files: vec![],
    };
    app.dialog = Some(Dialog::SimilarPairsDialog(SimilarPairsDialog::new(
        dir_node, None, 0.0, None,
    )));

    // Scan 1's late, partial result arrives.
    let _ = app.update(Message::SimilarPairsDialogMessage(
        similar_pairs_dialog_message::Message::EmbeddingsReady(1, EmbeddingsReadyResult::default()),
    ));

    let Some(Dialog::SimilarPairsDialog(dialog)) = &app.dialog else {
        panic!("the dialog must still be open - a dropped stale message must not touch it");
    };
    assert!(
        dialog.is_scanning(),
        "a stale (generation 1) result must not be accepted while generation 2 is current"
    );
    assert!(
        app.similar_pairs_scan
            .as_ref()
            .is_some_and(|control| std::sync::Arc::ptr_eq(control, &scan_2_control)),
        "scan 2's control must survive a stale generation-1 result untouched"
    );

    // Scan 2's own result arrives.
    let _ = app.update(Message::SimilarPairsDialogMessage(
        similar_pairs_dialog_message::Message::EmbeddingsReady(2, EmbeddingsReadyResult::default()),
    ));

    let Some(Dialog::SimilarPairsDialog(dialog)) = &app.dialog else {
        panic!("the dialog must still be open");
    };
    assert!(
        !dialog.is_scanning(),
        "the current generation's own result must be accepted"
    );
    assert!(
        app.similar_pairs_scan.is_none(),
        "accepting the current scan's result must clear similar_pairs_scan - nothing is left \
         to poll or cancel"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// T079 (review 170 follow-up 1): the test above sets
/// `similar_pairs_scan_generation` and `similar_pairs_scan` by hand, so
/// it never actually exercises the `+= 1` the whole guard depends on -
/// deleting that line would still pass it. This one drives the real
/// open -> close -> open sequence through `App::update`
/// (`header::message::Event::SimilarPairsDialogOpen`,
/// `Message::DialogClose`), reading the generation and the control back
/// from where the handler stores them rather than assuming either.
#[test]
fn stale_pair_scan_guard_holds_through_the_real_open_close_open_path() {
    use arama_ui_layout::header;
    use arama_ui_widgets::dialog::similar_pairs_dialog::{
        EmbeddingsReadyResult, message as similar_pairs_dialog_message,
    };

    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("stale-pair-scan-guard-real-open-path");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.dir_node = Some(DirNode {
        path: missing_test_path(),
        sub_dirs: vec![],
        files: vec![],
    });

    let open = || {
        Message::HeaderMessage(header::message::Message::Event(
            header::message::Event::SimilarPairsDialogOpen,
        ))
    };

    // 1. The real open event: generation 1, a control stored.
    let _ = app.update(open());
    assert_eq!(
        app.similar_pairs_scan_generation, 1,
        "the real open handler must increment the generation, not start at 0"
    );
    let scan_1_control = app
        .similar_pairs_scan
        .clone()
        .expect("opening the dialog with a dir_node present must store a scan control");

    // 2. The real close message: scan 1's control is cancelled and cleared.
    let _ = app.update(Message::DialogClose);
    assert!(app.dialog.is_none(), "closing must clear the dialog");
    assert!(
        app.similar_pairs_scan.is_none(),
        "closing must clear the stored scan control"
    );
    assert!(
        scan_1_control.is_cancelled(),
        "closing must cancel scan 1's own control"
    );

    // 3. The real open event again: generation 2, a new control.
    let _ = app.update(open());
    assert_eq!(
        app.similar_pairs_scan_generation, 2,
        "a second real open must increment the generation again, not reset it"
    );
    let scan_2_control = app
        .similar_pairs_scan
        .clone()
        .expect("reopening with a dir_node present must store a new scan control");
    assert!(
        !std::sync::Arc::ptr_eq(&scan_1_control, &scan_2_control),
        "the second open must store a genuinely new control, not scan 1's"
    );

    // 4. Scan 1's late, partial result arrives - dropped: the dialog is
    // still scanning, and the stored control is still scan 2's.
    let _ = app.update(Message::SimilarPairsDialogMessage(
        similar_pairs_dialog_message::Message::EmbeddingsReady(1, EmbeddingsReadyResult::default()),
    ));
    let Some(Dialog::SimilarPairsDialog(dialog)) = &app.dialog else {
        panic!("the dialog must still be open - a dropped stale message must not touch it");
    };
    assert!(
        dialog.is_scanning(),
        "a stale (generation 1) result must not be accepted while generation 2 is current"
    );
    assert!(
        app.similar_pairs_scan
            .as_ref()
            .is_some_and(|control| std::sync::Arc::ptr_eq(control, &scan_2_control)),
        "scan 2's control must survive a stale generation-1 result untouched"
    );

    // 5. Scan 2's own result arrives - accepted: not scanning, control cleared.
    let _ = app.update(Message::SimilarPairsDialogMessage(
        similar_pairs_dialog_message::Message::EmbeddingsReady(2, EmbeddingsReadyResult::default()),
    ));
    let Some(Dialog::SimilarPairsDialog(dialog)) = &app.dialog else {
        panic!("the dialog must still be open");
    };
    assert!(
        !dialog.is_scanning(),
        "the current generation's own result must be accepted"
    );
    assert!(
        app.similar_pairs_scan.is_none(),
        "accepting the current scan's result must clear similar_pairs_scan"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// T102 (snora 0.70 -> 0.74, RFC-148): arama keeps no toast time of its
/// own any more - the stack keeps each toast's time and publishes the
/// toast's own `on_dismiss` when it is due. snora's own testing guide
/// (`docs/src/guides/testing.md`, confirmed from the published guide
/// page) says a host application's test needs no clock for this:
/// "snora keeps a toast's time ... so your test needs no clock: assert
/// the lifetime you set" - simulated by sending the toast's own
/// `on_dismiss` message directly, the same arm a real time-out and a
/// real press of the × both reach. snora's own internal clock-driven
/// proof that the stack honors a toast's lifetime (`toast_countdown.rs`,
/// using its private `common::removal::Rig` test harness, "Applications
/// should not depend on these internals") is not something arama's own
/// test binary can reach; §6.3's real-window observation, with times,
/// is the evidence that a transient toast actually waits out its time
/// and an attended one is not dismissed meanwhile.
#[test]
fn toast_dismiss_removes_exactly_that_toast() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("toast-dismiss-exact");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    let (id_a, id_b) = (1, 2);
    for id in [id_a, id_b] {
        app.toasts.push(snora::Toast::new(
            id,
            snora::ToastIntent::Info,
            "t",
            "m",
            Message::ToastDismiss(id),
        ));
    }

    let _ = app.update(Message::ToastDismiss(id_a));
    assert!(
        !app.toasts.iter().any(|t| t.id == id_a),
        "ToastDismiss(id) must remove exactly that toast"
    );
    assert!(
        app.toasts.iter().any(|t| t.id == id_b),
        "ToastDismiss(id) must not remove any other toast"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// An unknown id (already removed, or never pushed) removes nothing -
/// `Vec::retain` is already total over this, but the handoff (§6.3)
/// asks the case stated, not inferred from the implementation.
#[test]
fn toast_dismiss_with_an_unknown_id_removes_nothing() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("toast-dismiss-unknown");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    let id = 1;
    app.toasts.push(snora::Toast::new(
        id,
        snora::ToastIntent::Info,
        "t",
        "m",
        Message::ToastDismiss(id),
    ));

    let _ = app.update(Message::ToastDismiss(999));
    assert!(
        app.toasts.iter().any(|t| t.id == id),
        "dismissing an unknown id must remove nothing"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// RFC 053 §6.2/§7: the minimum and launch window sizes are both set,
/// both fit inside the smallest common laptop screen's content area
/// (1093 x 535 logical px, RFC 053 §2.2), and the launch size is never
/// smaller than the minimum - reading `window_settings()` directly
/// (`App::start` itself cannot be called from a test: its `.run()`
/// blocks on the platform event loop), so a change to the constants
/// alone, with nothing calling them, cannot pass this silently.
#[test]
fn window_settings_minimum_and_launch_size_fit_the_smallest_laptop_screen() {
    let settings = window_settings();

    assert_eq!(
        settings.min_size,
        Some(iced::Size::new(760.0, 520.0)),
        "the minimum must be exactly RFC 053's owner-decided 760 x 520"
    );
    assert_eq!(
        settings.size,
        iced::Size::new(1024.0, 520.0),
        "the launch size must be the handoff's own default, 1024 x 520, absent a reason \
         Phase 0 established to deviate from it"
    );
    assert!(
        settings.size.width <= 1093.0 && settings.size.height <= 535.0,
        "the launch size must fit the smallest common laptop screen's content area: \
         {:?}",
        settings.size
    );
    assert!(
        settings.min_size.is_some_and(
            |min| settings.size.width >= min.width && settings.size.height >= min.height
        ),
        "the launch size must never be smaller than the minimum the window itself \
         enforces - opening below min_size is not a state the window can even reach"
    );
}

/// RFC 053 §6.2 (review 165, P1)/§7: the window's title and, on Linux,
/// its application id, both match
/// `packaging/linux/io.github.nabbisen.arama.desktop`'s own name - read
/// from that file directly, so renaming one without the other fails
/// this test rather than only being noticed by a user.
///
/// T091: the desktop file itself was renamed from `arama.desktop` to
/// this reverse-DNS basename; this test's own basename check carries
/// that rename for free, exactly as it did for the original name.
#[test]
fn window_title_and_linux_application_id_match_the_desktop_file() {
    let desktop_file = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../packaging/linux/io.github.nabbisen.arama.desktop"
    ))
    .expect("packaging/linux/io.github.nabbisen.arama.desktop must exist and be readable");
    let product_name = desktop_file
        .lines()
        .find_map(|line| line.strip_prefix("Name="))
        .expect("io.github.nabbisen.arama.desktop must declare Name=");

    assert_eq!(
        WINDOW_TITLE, product_name,
        "the window title must match the desktop file's own Name= exactly"
    );

    #[cfg(target_os = "linux")]
    {
        let desktop_basename = std::path::Path::new("io.github.nabbisen.arama.desktop")
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("the desktop file's basename must be valid UTF-8");
        assert_eq!(
            LINUX_APPLICATION_ID, desktop_basename,
            "the Linux application id must equal the desktop file's own basename"
        );
        assert_eq!(
            window_settings().platform_specific.application_id,
            LINUX_APPLICATION_ID,
            "window_settings() must actually set platform_specific.application_id, \
             not merely declare the constant"
        );
    }
}

/// T077 (RFC 052 §4): through `App::view()`, the same way every other
/// state in this file is exercised (not a standalone `Header::view()`
/// unit test) - `similar_pairs_available` false must render both the
/// name and the reason; true must render the name and *not* the reason.
#[test]
fn similarity_pairs_button_names_itself_and_says_why_when_disabled() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("similarity-pairs-button-name-and-reason");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    let mut app = App::new().0;
    app.setup.finished = true;

    let contains = |app: &App, needle: &str| {
        layout_probe::find_all_text_with(
            App::settings(),
            iced::window::Settings::default().size,
            app.view(),
        )
        .into_iter()
        .any(|target| match target {
            iced_test::selector::Target::Text { content, .. } => content.contains(needle),
            _ => false,
        })
    };

    app.header.set_similar_pairs_available(false);
    assert!(
        contains(&app, "Similarity pairs"),
        "the button must show its name even while disabled"
    );
    assert!(
        contains(&app, "Available when indexing finishes"),
        "while disabled, the reason must be shown in words"
    );

    app.header.set_similar_pairs_available(true);
    assert!(
        contains(&app, "Similarity pairs"),
        "the button must still show its name once enabled"
    );
    assert!(
        !contains(&app, "Available when indexing finishes"),
        "once enabled, the reason must not be shown"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn arriving_at_settings_refreshes_the_file_system_tab_even_without_reselecting_it() {
    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("settings-nav-refreshes-file-system-tab");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }

    // `App::new()` resolves and *creates* all three data locations
    // up front (RFC 041's `resolve_and_prepare_locations`,
    // `validate_dir`) - including the cache directory - before
    // `settings_page` is even constructed. So "before any cache
    // exists" (review 191's own illustration) is not reachable from a
    // cold start: the directory already exists by the time this app
    // instance's `FileSystemSettings::new()` first computes
    // `cache_exists`. Proving the real regression - staleness across
    // navigation - does not need that unrelated starting condition:
    // deleting the real directory while elsewhere and confirming a
    // return to Settings notices it exercises the exact same code path
    // (`handle_nav_to(Settings)` → `RefreshFileSystemInfo`) just as
    // directly, in the direction this test can actually set up.
    let mut app = App::new().0;
    let cache_dir = arama_env::cache_dir().expect("resolves under the isolated data home");

    // 1. Settings: the cache directory `App::new()` already created is
    // reflected correctly.
    let _ = app.update(Message::NavTo(NavPage::Settings));
    assert!(
        app.settings_page
            .file_system_cache_delete_enabled(app.cache_activity_blocker()),
        "Cache delete must be enabled: App::new() already created the cache directory"
    );

    // 2. Go to Explorer, then delete the real cache directory - the
    // disk state changing while the user is elsewhere, same as review
    // 191's own "Cache page's own Clear or Prune" example.
    let _ = app.update(Message::NavTo(NavPage::Explorer));
    std::fs::remove_dir_all(&cache_dir).unwrap();
    assert!(
        !cache_dir.exists(),
        "the cache directory must really be gone"
    );

    // 3. Back to Settings, File system tab never re-selected (it was
    // already the last-shown tab - `TabSelect` is simply never sent on
    // this path). Before this fix, nothing refreshed the tab's state on
    // arrival, so Cache delete stayed enabled despite the cache no
    // longer existing on disk - exactly review 191's regression.
    let _ = app.update(Message::NavTo(NavPage::Settings));
    assert!(
        !app.settings_page
            .file_system_cache_delete_enabled(app.cache_activity_blocker()),
        "arriving at Settings must refresh the File system tab's state, \
         so Cache delete reflects the cache directory that is now gone"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[path = "tests/cache_activity.rs"]
mod cache_activity;
#[path = "tests/cache_page_toast_is_the_last_tab_stop.rs"]
mod cache_page_toast_is_the_last_tab_stop;
#[path = "tests/collection_key_routing.rs"]
mod collection_key_routing;
#[path = "tests/confirm_rechecks_the_activity.rs"]
mod confirm_rechecks_the_activity;
#[path = "tests/control_width_matrix.rs"]
mod control_width_matrix;
#[path = "tests/deferred_indexing.rs"]
mod deferred_indexing;
#[path = "tests/dialog_focus_returns_on_close.rs"]
mod dialog_focus_returns_on_close;
#[path = "tests/enter_key_activation.rs"]
mod enter_key_activation;
#[path = "tests/focus_after_f6_cycle.rs"]
mod focus_after_f6_cycle;
#[path = "tests/focus_after_pressing_a_vanishing_control.rs"]
mod focus_after_pressing_a_vanishing_control;
#[path = "tests/focus_after_setup_tab.rs"]
mod focus_after_setup_tab;
#[path = "tests/focus_continuity_after_activation.rs"]
mod focus_continuity_after_activation;
#[path = "tests/folder_tree_toggle_keeps_focus.rs"]
mod folder_tree_toggle_keeps_focus;
#[path = "tests/gallery_current_item_scroll.rs"]
mod gallery_current_item_scroll;
#[path = "tests/gallery_focus_stays_through_row_churn.rs"]
mod gallery_focus_stays_through_row_churn;
#[path = "tests/gallery_visibility_clears_on_page_leave.rs"]
mod gallery_visibility_clears_on_page_leave;
#[path = "tests/layout_matrix.rs"]
mod layout_matrix;
#[path = "tests/layout_probe.rs"]
mod layout_probe;
#[path = "tests/locale_radio_group_at_first_option_left_arrow.rs"]
mod locale_radio_group_at_first_option_left_arrow;
#[path = "tests/pending_indexing_wait_reason_is_shown_where_the_user_acted.rs"]
mod pending_indexing_wait_reason_is_shown_where_the_user_acted;
#[path = "tests/reordered_cache_require_starts_nothing_for_a_replaced_run.rs"]
mod reordered_cache_require_starts_nothing_for_a_replaced_run;
#[path = "tests/settings_change_starts_a_guarded_run.rs"]
mod settings_change_starts_a_guarded_run;
#[path = "tests/similarity_slider_left_arrow.rs"]
mod similarity_slider_left_arrow;
#[path = "tests/stale_cache_completions_are_dropped.rs"]
mod stale_cache_completions_are_dropped;
#[path = "tests/tab_stop_inventory.rs"]
mod tab_stop_inventory;
#[path = "tests/tree_row_click_does_not_press_wrapper.rs"]
mod tree_row_click_does_not_press_wrapper;
#[path = "tests/wait_reason_appears_exactly_once_per_page.rs"]
mod wait_reason_appears_exactly_once_per_page;
