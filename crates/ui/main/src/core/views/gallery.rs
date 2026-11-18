use std::{collections::BTreeMap, path::PathBuf};

pub mod message;
mod update;
mod view;

const SPACING: u16 = 10;

/// Gallery state: holds the directory-to-thumbnails mapping and the
/// filename filter string.
///
/// T089 (RFC 048 §2): the inner map is keyed by the file's own path
/// string (`BTreeMap`, not a hash map), so iterating it - which is what
/// `view.rs` does to lay out a folder's thumbnails - visits files in
/// code-point order. It used to be `iced::wgpu::naga::FastHashMap`, the
/// GPU shader compiler's hash map pulled in by accident for a UI type,
/// whose iteration order is stable within one run but arbitrary between
/// runs and meaningless to a user.
#[derive(Default)]
pub struct Gallery {
    dir_path_thumbnail_path_map: BTreeMap<PathBuf, BTreeMap<String, String>>,
    filter: String,
}

impl Gallery {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_dir_path_thumbnail_path_map(
        &mut self,
        value: BTreeMap<PathBuf, BTreeMap<String, String>>,
    ) {
        self.dir_path_thumbnail_path_map = value;
    }

    /// T089: renamed from `embedding_cached` (review 134; RFC 047 §3.4
    /// already stopped treating this as an embedding signal). This reads
    /// nothing about embeddings - it is a `&self` read of whether any
    /// folder has more than one file, which is what makes a *Similar
    /// pairs* search meaningful at all regardless of whether embedding
    /// ever ran.
    pub fn has_a_folder_with_two_files(&self) -> bool {
        self.dir_path_thumbnail_path_map
            .iter()
            .any(|x| 1 < x.1.len())
    }

    #[cfg(test)]
    pub(crate) fn files_in_dir_in_render_order(&self, dir: &PathBuf) -> Vec<String> {
        self.dir_path_thumbnail_path_map
            .get(dir)
            .map(|files| files.keys().cloned().collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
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
        gallery.set_dir_path_thumbnail_path_map(outer);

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
        gallery.set_dir_path_thumbnail_path_map(outer);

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
        gallery.set_dir_path_thumbnail_path_map(outer);

        assert!(gallery.has_a_folder_with_two_files());
    }
}
