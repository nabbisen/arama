use arama_cache::{CacheConfig, DbLocation, ImageCacheConfig, ImageCacheWriter, LookupResult};

use crate::helpers::{MINIMAL_JPEG, image_writer_with_db, tmp_db, upsert_image};

// ---------------------------------------------------------------------------
// RFC 004 — per-directory clearing
// ---------------------------------------------------------------------------

#[test]
fn delete_in_dir_removes_entries_and_thumbnails() {
    let thumb_dir = tempfile::TempDir::new().unwrap();
    let db = tmp_db();
    let writer = ImageCacheWriter::as_session(ImageCacheConfig {
        cache_config: CacheConfig {
            db_location: DbLocation::Custom(db.path().to_path_buf()),
            read_conns: 2,
            thumbnail_dir: Some(thumb_dir.path().to_path_buf()),
        },
    })
    .unwrap();

    let target_dir = tempfile::TempDir::new().unwrap();
    let sibling_dir = tempfile::TempDir::new().unwrap();
    // Real JPEG content so thumbnail generation succeeds.
    let target = target_dir.path().join("a.jpg");
    std::fs::write(&target, MINIMAL_JPEG).unwrap();
    let sibling = sibling_dir.path().join("b.jpg");
    std::fs::write(&sibling, MINIMAL_JPEG).unwrap();

    upsert_image(&writer, &target);
    upsert_image(&writer, &sibling);

    // Both thumbnails exist before clearing.
    let thumb_count_before = std::fs::read_dir(thumb_dir.path()).unwrap().count();
    assert_eq!(thumb_count_before, 2);

    let removed = writer.delete_in_dir(target_dir.path()).unwrap();
    assert_eq!(removed, 1);

    // Entry gone, sibling untouched.
    assert!(matches!(
        writer.lookup(&target).unwrap(),
        LookupResult::Miss
    ));
    assert!(matches!(
        writer.lookup(&sibling).unwrap(),
        LookupResult::Hit(_)
    ));

    // Target thumbnail removed; sibling's remains.
    let thumb_count_after = std::fs::read_dir(thumb_dir.path()).unwrap().count();
    assert_eq!(thumb_count_after, 1);
}

#[test]
fn delete_in_dir_is_not_recursive() {
    let db = tmp_db();
    let writer = image_writer_with_db(&db);

    let parent = tempfile::TempDir::new().unwrap();
    let child = parent.path().join("sub");
    std::fs::create_dir(&child).unwrap();

    let in_parent = parent.path().join("p.bin");
    std::fs::write(&in_parent, b"parent").unwrap();
    let in_child = child.join("c.bin");
    std::fs::write(&in_child, b"child").unwrap();

    upsert_image(&writer, &in_parent);
    upsert_image(&writer, &in_child);

    let removed = writer.delete_in_dir(parent.path()).unwrap();
    assert_eq!(removed, 1, "only the direct child entry is removed");

    assert!(matches!(
        writer.lookup(&in_parent).unwrap(),
        LookupResult::Miss
    ));
    assert!(matches!(
        writer.lookup(&in_child).unwrap(),
        LookupResult::Hit(_)
    ));
}
