use arama_cache::LookupResult;

use crate::helpers::{TempFile, image_writer_with_db, tmp_db, upsert_image};

#[test]
fn delete_removes_image_entry() {
    let db = tmp_db();
    let writer = image_writer_with_db(&db);
    let file = TempFile::new(b"to delete");
    upsert_image(&writer, file.path());
    assert!(writer.delete(file.path()).unwrap());
    assert!(matches!(
        writer.lookup(file.path()).unwrap(),
        LookupResult::Miss
    ));
}

#[test]
fn list_paths_returns_all_registered() {
    let db = tmp_db();
    let writer = image_writer_with_db(&db);
    let files: Vec<_> = (0..3)
        .map(|i| TempFile::new(format!("f{i}").as_bytes()))
        .collect();
    for f in &files {
        upsert_image(&writer, f.path());
    }
    assert_eq!(writer.list_paths().unwrap().len(), 3);
}
