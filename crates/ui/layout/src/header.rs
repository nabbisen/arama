mod dir_nav;
pub mod message;
mod update;
pub mod view;

use dir_nav::DirNav;

#[derive(Clone, Debug)]
pub struct Header {
    dir_nav: DirNav,
    /// T089: renamed from `embedding_cached`, which named how this used
    /// to be computed, not what it means to this widget - whether the
    /// *Similar pairs* button is enabled (RFC 047 §3.4/§7.1's gate).
    similar_pairs_available: bool,
}

impl Header {
    /// T086 (RFC 054 §3.3): a stable id so the Similar pairs dialog can
    /// return focus here when it closes.
    pub const SIMILAR_PAIRS_BUTTON_ID: &'static str = "similar-pairs-button";

    pub fn new(path: &str) -> Self {
        Self {
            dir_nav: DirNav::new(path),
            similar_pairs_available: false,
        }
    }

    pub fn set_similar_pairs_available(&mut self, similar_pairs_available: bool) {
        self.similar_pairs_available = similar_pairs_available;
    }

    /// Sync the header path input after an external navigation (e.g. aside tree click).
    pub fn set_path(&mut self, path: &str) {
        self.dir_nav.set_path(path);
    }
}
