use crate::helpers::{files_in_dir, image_writer_with_db, tmp_db, upsert_image};

// ---------------------------------------------------------------------------
// RFC 004 — directory summaries
// ---------------------------------------------------------------------------

#[test]
fn summarize_by_dir_groups_and_aggregates() {
    let db = tmp_db();
    let writer = image_writer_with_db(&db);

    let dir_a = tempfile::TempDir::new().unwrap();
    let dir_b = tempfile::TempDir::new().unwrap();
    let a_files = files_in_dir(dir_a.path(), &[b"aaaa", b"bbbbbb", b"cc"]); // 4+6+2 = 12 bytes
    let b_files = files_in_dir(dir_b.path(), &[b"zzzzzzzz"]); // 8 bytes

    for p in a_files.iter().chain(b_files.iter()) {
        upsert_image(&writer, p);
    }

    let mut summaries = writer.as_reader().summarize_by_dir().unwrap();
    summaries.sort_by(|x, y| x.dir_path.cmp(&y.dir_path));
    assert_eq!(summaries.len(), 2);

    let canon_a = dir_a.path().canonicalize().unwrap();
    let a = summaries
        .iter()
        .find(|s| s.dir_path == canon_a.to_string_lossy())
        .expect("dir A summary present");
    assert_eq!(a.file_count, 3);
    assert_eq!(a.total_size, 12);
    assert!(0 < a.latest_cached_at, "timestamp recorded");

    let canon_b = dir_b.path().canonicalize().unwrap();
    let b = summaries
        .iter()
        .find(|s| s.dir_path == canon_b.to_string_lossy())
        .expect("dir B summary present");
    assert_eq!(b.file_count, 1);
    assert_eq!(b.total_size, 8);
}

#[test]
fn summarize_by_dir_empty_cache() {
    let db = tmp_db();
    let writer = image_writer_with_db(&db);
    let summaries = writer.as_reader().summarize_by_dir().unwrap();
    assert!(summaries.is_empty());
}
