use arama_cache::{CacheRead, LookupResult};

use crate::helpers::{TempFile, image_writer_with_db, tmp_db, upsert_image};

#[test]
fn as_reader_shares_store() {
    let db = tmp_db();
    let writer = image_writer_with_db(&db);
    let file = TempFile::new(b"reader test");
    upsert_image(&writer, file.path());
    match writer.as_reader().lookup(file.path()).unwrap() {
        LookupResult::Hit(_) => {}
        other => panic!("expected Hit, got {:?}", other),
    }
}

#[test]
fn reader_clones_share_store() {
    let db = tmp_db();
    let writer = image_writer_with_db(&db);
    let file = TempFile::new(b"clone reader test");
    upsert_image(&writer, file.path());
    let r1 = writer.as_reader();
    let r2 = r1.clone();
    assert!(matches!(
        r1.lookup(file.path()).unwrap(),
        LookupResult::Hit(_)
    ));
    assert!(matches!(
        r2.lookup(file.path()).unwrap(),
        LookupResult::Hit(_)
    ));
}

#[test]
fn cache_read_trait_works_via_image_reader() {
    let db = tmp_db();
    let writer = image_writer_with_db(&db);
    let file = TempFile::new(b"trait test");
    upsert_image(&writer, file.path());
    let reader: &dyn CacheRead = &writer.as_reader();
    assert!(reader.check(file.path()).unwrap());
    assert_eq!(reader.list_paths().unwrap().len(), 1);
}
