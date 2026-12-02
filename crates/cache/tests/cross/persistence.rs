use arama_cache::{DbLocation, ImageCacheWriter, LookupResult, UpsertImageRequest};

use crate::helpers::{TempFile, tmp_db};

#[test]
fn onetime_persists_across_instances() {
    let db = tmp_db();
    let loc = DbLocation::Custom(db.path().to_path_buf());
    let file = TempFile::new(b"onetime test");

    ImageCacheWriter::onetime(loc.clone())
        .unwrap()
        .upsert(UpsertImageRequest {
            path: file.path().to_path_buf(),
            clip_vector: None,
        })
        .unwrap();

    match ImageCacheWriter::onetime(loc)
        .unwrap()
        .lookup(file.path())
        .unwrap()
    {
        LookupResult::Hit(_) => {}
        other => panic!("expected Hit, got {:?}", other),
    }
}
