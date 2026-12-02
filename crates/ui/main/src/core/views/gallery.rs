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
mod tests;
