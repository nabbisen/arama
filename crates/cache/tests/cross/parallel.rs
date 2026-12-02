use arama_cache::{CacheConfig, DbLocation, ImageCacheConfig, ImageCacheWriter, LookupResult};

use crate::helpers::{TempFile, tmp_db, upsert_image};

#[test]
fn parallel_lookup_with_threads() {
    let db = tmp_db();
    let writer = ImageCacheWriter::as_session(ImageCacheConfig {
        cache_config: CacheConfig {
            db_location: DbLocation::Custom(db.path().to_path_buf()),
            read_conns: 8,
            thumbnail_dir: None,
        },
    })
    .unwrap();

    let files: Vec<_> = (0..8)
        .map(|i| TempFile::new(format!("parallel image {i}").as_bytes()))
        .collect();
    for f in &files {
        upsert_image(&writer, f.path());
    }

    let reader = writer.as_reader();
    let hits = std::sync::Arc::new(std::sync::Mutex::new(0usize));

    std::thread::scope(|s| {
        let handles: Vec<_> = files
            .iter()
            .map(|f| {
                let r = reader.clone();
                let path = f.path.clone();
                let hits = hits.clone();
                s.spawn(move || {
                    if matches!(r.lookup(&path).unwrap(), LookupResult::Hit(_)) {
                        *hits.lock().unwrap() += 1;
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
    });

    assert_eq!(*hits.lock().unwrap(), files.len());
}
