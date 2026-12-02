use std::path::Path;

use crate::helpers::tmp_db;
use crate::maintenance;

#[test]
fn footprint_counts_database_sidecars_and_thumbnail_dir() {
    let db = tmp_db();
    let thumb_dir = tempfile::TempDir::new().unwrap();
    std::fs::write(thumb_dir.path().join("a.jpg"), b"123").unwrap();
    std::fs::create_dir(thumb_dir.path().join("nested")).unwrap();
    std::fs::write(thumb_dir.path().join("nested").join("b.jpg"), b"12345").unwrap();
    std::fs::write(sidecar(db.path(), "-wal"), b"1234567").unwrap();
    std::fs::write(sidecar(db.path(), "-shm"), b"12345678901").unwrap();

    let footprint = maintenance(&db, thumb_dir.path()).footprint().unwrap();

    assert_eq!(footprint.database_bytes, 0);
    assert_eq!(footprint.database_sidecar_bytes, 18);
    assert_eq!(footprint.thumbnail_bytes, 8);
    assert_eq!(footprint.total_bytes, 26);
}

fn sidecar(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    os.into()
}
