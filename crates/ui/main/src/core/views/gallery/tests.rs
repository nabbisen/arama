use std::collections::BTreeMap;
use std::path::PathBuf;

use super::Gallery;

/// RFC 048 §2 / T089 §7: files inserted in shuffled (non-sorted) call
/// order must still iterate in code-point order - `B.jpg` before
/// `a.jpg` (capitals sort before lowercase), `IMG_10` before `IMG_2`
/// (`'1'` < `'2'` as the third character, string comparison, not a
/// numeric one). `files_in_dir_in_render_order` reads straight off
/// the same map `gallery/view.rs`'s `columns_in_rows` iterates with
/// no sort of its own (`map.iter()`, then `.filter()`/`.chunks()` -
/// confirmed by reading that function - never a `.sort()`), so this
/// map order *is* the order thumbnails render in.
#[test]
fn files_inserted_in_shuffled_order_render_in_code_point_order() {
    let dir = PathBuf::from("/fixture/dir");
    let mut shuffled_insertion = BTreeMap::new();
    for (key, thumb) in [
        ("a.jpg", "a-thumb"),
        ("IMG_2.jpg", "img2-thumb"),
        ("B.jpg", "b-thumb"),
        ("IMG_10.jpg", "img10-thumb"),
    ] {
        shuffled_insertion.insert(key.to_owned(), thumb.to_owned());
    }
    let mut outer = BTreeMap::new();
    outer.insert(dir.clone(), shuffled_insertion);

    let mut gallery = Gallery::new();
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, 100, 1.0);

    assert_eq!(
        gallery.files_in_dir_in_render_order(&dir),
        vec!["B.jpg", "IMG_10.jpg", "IMG_2.jpg", "a.jpg"],
        "code-point order: capitals before lowercase, and \
         'IMG_10' before 'IMG_2' because '1' < '2' as the third \
         character of a string comparison - exactly RFC 048 §2's \
         own two examples"
    );
}

#[test]
fn a_single_file_folder_does_not_count_as_having_a_pair() {
    let dir = PathBuf::from("/fixture/dir");
    let mut inner = BTreeMap::new();
    inner.insert("only.jpg".to_owned(), "only-thumb".to_owned());
    let mut outer = BTreeMap::new();
    outer.insert(dir, inner);

    let mut gallery = Gallery::new();
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, 100, 1.0);

    assert!(!gallery.has_a_folder_with_two_files());
}

#[test]
fn a_folder_with_two_files_does_count_as_having_a_pair() {
    let dir = PathBuf::from("/fixture/dir");
    let mut inner = BTreeMap::new();
    inner.insert("one.jpg".to_owned(), "one-thumb".to_owned());
    inner.insert("two.jpg".to_owned(), "two-thumb".to_owned());
    let mut outer = BTreeMap::new();
    outer.insert(dir, inner);

    let mut gallery = Gallery::new();
    let _ = gallery.set_dir_path_thumbnail_path_map(outer, 100, 1.0);

    assert!(gallery.has_a_folder_with_two_files());
}
