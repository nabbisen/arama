use super::*;

/// RFC 041 §5: "the mistake most likely to pass review and hurt users
/// later." `local_dir()`/`cache_dir()` only compute a path - unlike
/// `validate_dir`, they never touch the filesystem - so this is safe
/// to run on a real machine, CI or not, without any override.
#[test]
#[cfg(windows)]
fn windows_local_and_cache_dirs_resolve_under_the_local_not_roaming_profile() {
    let local = local_dir().unwrap().to_string_lossy().to_lowercase();
    let cache = cache_dir().unwrap().to_string_lossy().to_lowercase();
    assert!(
        local.contains("local") && !local.contains("roaming"),
        "models must resolve under %LOCALAPPDATA%, not the roaming profile: {local}"
    );
    assert!(
        cache.contains("local") && !cache.contains("roaming"),
        "cache must resolve under %LOCALAPPDATA%, not the roaming profile: {cache}"
    );
}

/// Same read-only guarantee as the Windows check above, for macOS's own
/// split: `directories` has no roaming/local distinction there, but
/// models and cache must still land in the two conventional, distinct
/// per-user locations rather than collapsing onto the same folder.
#[test]
#[cfg(target_os = "macos")]
fn macos_local_and_cache_dirs_resolve_under_their_conventional_locations() {
    let local = local_dir().unwrap();
    let cache = cache_dir().unwrap();
    assert!(
        local.to_string_lossy().contains("Application Support"),
        "models must resolve under ~/Library/Application Support: {local:?}"
    );
    assert!(
        cache.to_string_lossy().contains("Library/Caches"),
        "cache must resolve under ~/Library/Caches: {cache:?}"
    );
    assert_ne!(local, cache);
}

/// Linux's split is driven by `$XDG_DATA_HOME`/`$XDG_CACHE_HOME`
/// (falling back to `~/.local/share`/`~/.cache`). Overriding those env
/// vars, unlike `ARAMA_DATA_HOME`, exercises the real `directories`
/// resolution path rather than bypassing it - still zero filesystem
/// I/O, so still safe anywhere. `ARAMA_DATA_HOME` is cleared for the
/// duration of this test (T083): `local_dir()`/`cache_dir()` check it
/// first, so a caller running this suite under the isolation every
/// handoff requires (`ARAMA_DATA_HOME` set into `.git-exclude/tmp/`)
/// would otherwise see this test short-circuit before ever reaching
/// the `XDG_*` values it exists to check - exactly the "push people to
/// drop the isolation" failure mode this task closes.
///
/// Task 023: this is the one test in this file still allowed to mutate
/// real process environment, and it is safe only because nothing else
/// in *this* binary shares that assumption - it is the sole test that
/// still calls the real, env-reading `local_dir()`/`cache_dir()` (every
/// other test below goes through the `_with_override`/`_from` pure
/// seam instead, precisely to avoid this), and `#[cfg(target_os)]`
/// makes it mutually exclusive with the Windows/macOS platform checks
/// above, which never coexist with it in one compiled binary. Do not
/// add a second real-`local_dir()`/`cache_dir()`-calling test to this
/// file without re-establishing that isolation.
#[test]
#[cfg(target_os = "linux")]
fn linux_local_and_cache_dirs_respect_xdg_overrides() {
    let previous_data_home = env::var_os(DATA_HOME_ENV_VAR);
    let previous_data = env::var_os("XDG_DATA_HOME");
    let previous_cache = env::var_os("XDG_CACHE_HOME");
    let scratch = std::env::temp_dir().join(format!(
        "arama-dir-test-{}-xdg-override",
        std::process::id()
    ));
    unsafe {
        env::remove_var(DATA_HOME_ENV_VAR);
        env::set_var("XDG_DATA_HOME", scratch.join("data"));
        env::set_var("XDG_CACHE_HOME", scratch.join("cache"));
    }

    let local = local_dir().unwrap();
    let cache = cache_dir().unwrap();

    unsafe {
        match &previous_data_home {
            Some(value) => env::set_var(DATA_HOME_ENV_VAR, value),
            None => env::remove_var(DATA_HOME_ENV_VAR),
        }
        match &previous_data {
            Some(value) => env::set_var("XDG_DATA_HOME", value),
            None => env::remove_var("XDG_DATA_HOME"),
        }
        match &previous_cache {
            Some(value) => env::set_var("XDG_CACHE_HOME", value),
            None => env::remove_var("XDG_CACHE_HOME"),
        }
    }

    assert_eq!(local, scratch.join("data/arama"));
    assert_eq!(cache, scratch.join("cache/arama"));
}

/// Task 023 (Defect 1): `data_home_override_from`'s glue reads the
/// right variable name and turns a present value into a path - a stub
/// closure proves this without ever touching real process environment,
/// so this test cannot race any other test no matter how it is run.
#[test]
fn data_home_override_from_reads_the_named_var_via_the_injected_getenv() {
    let seen = std::cell::RefCell::new(None);
    let result = data_home_override_from(|name| {
        *seen.borrow_mut() = Some(name.to_owned());
        Some(OsString::from("/scratch/arama-data-home"))
    });

    assert_eq!(seen.into_inner().as_deref(), Some(DATA_HOME_ENV_VAR));
    assert_eq!(result, Some(PathBuf::from("/scratch/arama-data-home")));
}

#[test]
fn data_home_override_from_is_none_when_the_injected_getenv_finds_nothing() {
    assert_eq!(data_home_override_from(|_| None), None);
}

/// The override must affect both locations identically, or a scratch
/// profile using it would see models and cache split across two
/// different roots - the exact "both locations populated" trap RFC 041
/// exists to avoid, self-inflicted by the test isolation mechanism.
///
/// Task 023 (Defect 1): previously proved this by mutating
/// `ARAMA_DATA_HOME` and calling the real `local_dir()`/`cache_dir()` -
/// exactly the process-global mutation that raced
/// `macos_local_and_cache_dirs_resolve_under_their_conventional_locations`
/// on CI. Calling the `_with_override` seam directly with an explicit
/// value proves the same thing without touching the environment at
/// all, so there is nothing left to race.
#[test]
fn data_home_override_scopes_both_local_and_cache_dirs_under_one_root() {
    let root = PathBuf::from("/scratch/arama-data-home-scoping");

    let local = local_dir_with_override(Some(&root)).unwrap();
    let cache = cache_dir_with_override(Some(&root)).unwrap();

    assert_eq!(local, root.join(LOCAL_DIR));
    assert_eq!(cache, root.join(CACHE_DIR));
    assert_eq!(local.parent(), cache.parent());
}
