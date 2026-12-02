use std::fs;

use super::append_to_path;

#[test]
fn append_to_path_creates_the_file_and_its_parent_directory() {
    let dir = std::env::temp_dir().join(format!(
        "arama-diagnostic-test-{}-fresh",
        std::process::id()
    ));
    let path = dir.join("diagnostic.log");
    let _ = fs::remove_dir_all(&dir);

    append_to_path(&path, "first line").unwrap();

    assert_eq!(fs::read_to_string(&path).unwrap(), "first line\n");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn append_to_path_adds_to_an_existing_file_rather_than_overwriting_it() {
    let dir = std::env::temp_dir().join(format!(
        "arama-diagnostic-test-{}-append",
        std::process::id()
    ));
    let path = dir.join("diagnostic.log");
    let _ = fs::remove_dir_all(&dir);

    append_to_path(&path, "first line").unwrap();
    append_to_path(&path, "second line").unwrap();

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "first line\nsecond line\n"
    );
    fs::remove_dir_all(&dir).unwrap();
}
