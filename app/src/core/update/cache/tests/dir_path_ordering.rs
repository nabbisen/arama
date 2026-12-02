use std::path::PathBuf;

use arama_env::DATA_HOME_ENV_VAR;
use swdir::DirNode;

use crate::core::ARAMA_DATA_HOME_TEST_LOCK;
use crate::core::update::cache::dir_path_thumbnail_path_map;

/// RFC 048 §2 / T089 §7: `dir_path_thumbnail_path_map` is the real
/// producer `handle_thumbnail_cache_finished` feeds into
/// `Gallery::set_dir_path_thumbnail_path_map` - this proves the
/// production path itself orders files by code-point order of their
/// (canonicalized) path string, not only `Gallery`'s own map in
/// isolation (`crates/ui/main/src/core/views/gallery.rs`'s own test
/// covers that half). Files are listed on `DirNode.files` in
/// shuffled order; since every file sits in the same directory, their
/// canonicalized paths share an identical prefix, so the comparison
/// reduces to comparing filenames - same two examples as RFC 048 §2:
/// `B.jpg` before `a.jpg`, `IMG_10.jpg` before `IMG_2.jpg`.
#[test]
fn dir_path_thumbnail_path_map_orders_real_files_by_code_point_order() {
    use arama_cache::{DbLocation, ImageCacheReader, VideoCacheReader};
    use arama_env::cache_storage_path;

    let _guard = ARAMA_DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(DATA_HOME_ENV_VAR);
    let data_home =
        std::env::temp_dir().join(format!("arama-t089-order-{}-data", std::process::id()));
    let source_dir =
        std::env::temp_dir().join(format!("arama-t089-order-{}-source", std::process::id()));
    let _ = std::fs::remove_dir_all(&data_home);
    let _ = std::fs::remove_dir_all(&source_dir);
    std::fs::create_dir_all(&source_dir).unwrap();
    unsafe {
        std::env::set_var(DATA_HOME_ENV_VAR, &data_home);
    }

    // Shuffled, deliberately not in sorted order already.
    let names = ["a.jpg", "IMG_2.jpg", "B.jpg", "IMG_10.jpg"];
    let files: Vec<PathBuf> = names
        .iter()
        .map(|name| {
            let path = source_dir.join(name);
            std::fs::write(&path, b"x").unwrap();
            path
        })
        .collect();
    let dir_node = DirNode {
        path: source_dir.clone(),
        sub_dirs: vec![],
        files,
    };

    let cache_path = cache_storage_path().expect("resolves under the isolated data home");
    let image_cache_reader = ImageCacheReader::onetime(DbLocation::Custom(cache_path.clone()))
        .expect("fresh reader creates its own schema");
    let video_cache_reader = VideoCacheReader::onetime(DbLocation::Custom(cache_path))
        .expect("fresh reader creates its own schema");

    let map = dir_path_thumbnail_path_map(&dir_node, &image_cache_reader, &video_cache_reader);
    let rendered_order: Vec<String> = map
        .get(&source_dir)
        .expect("the source directory is a key")
        .keys()
        .map(|key| {
            std::path::Path::new(key)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string()
        })
        .collect();

    assert_eq!(
        rendered_order,
        vec!["B.jpg", "IMG_10.jpg", "IMG_2.jpg", "a.jpg"],
        "the real producer must order files by code-point order of \
         their path string, exactly like Gallery's own map"
    );

    unsafe {
        match &previous {
            Some(value) => std::env::set_var(DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&data_home);
    let _ = std::fs::remove_dir_all(&source_dir);
}
