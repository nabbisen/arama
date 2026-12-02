use crate::core::update::cache::delete_dir_contents;

/// Task 039 acceptance criterion 4: the directory itself must survive.
#[test]
fn delete_dir_contents_removes_entries_but_keeps_the_directory_itself() {
    let dir = std::env::temp_dir().join(format!(
        "arama-cache-delete-test-{}-contents",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("thumbnail")).unwrap();
    std::fs::write(dir.join("thumbnail/a.jpg"), b"x").unwrap();
    std::fs::write(dir.join("cache-v2.sqlite"), b"x").unwrap();

    let result = delete_dir_contents(&dir);

    assert_eq!(result, Ok(()));
    assert!(dir.exists(), "the directory itself must still exist");
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        0,
        "every entry inside it must be gone"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn delete_dir_contents_on_an_already_empty_directory_succeeds() {
    let dir = std::env::temp_dir().join(format!(
        "arama-cache-delete-test-{}-empty",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    assert_eq!(delete_dir_contents(&dir), Ok(()));
    assert!(dir.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Task 039: "one locked file does not leave the rest of a stale
/// cache behind" - a real permission failure on one entry must not
/// stop the others from being removed. Unix-only: a 000-mode
/// subdirectory is not a portable way to force this on every
/// platform this project ships for, and this exact path was already
/// verified live, once, in the review package (a real "Permission
/// denied (os error 13)" toast).
#[cfg(unix)]
#[test]
fn delete_dir_contents_removes_every_entry_it_can_even_when_one_entry_fails() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!(
        "arama-cache-delete-test-{}-partial-failure",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("removable.txt"), b"x").unwrap();
    let locked = dir.join("locked");
    std::fs::create_dir_all(locked.join("inner")).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();

    let result = delete_dir_contents(&dir);

    assert!(result.is_err(), "the locked entry's failure must surface");
    assert!(
        !dir.join("removable.txt").exists(),
        "the removable entry must not be left behind by the locked one's failure"
    );
    assert!(
        locked.exists(),
        "the locked entry itself is the one that could not be removed"
    );

    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
