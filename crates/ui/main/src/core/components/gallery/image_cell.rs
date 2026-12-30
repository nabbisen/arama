use std::path::PathBuf;

use arama_ui_widgets::media_preview::Preview;

pub mod message;
mod view;

/// T110 (handoff §6.5, R9): a cell no longer builds its own `Handle`
/// from `thumbnail_path` - it draws whatever `Preview` the gallery's
/// own `PreviewStore` already holds for that path
/// (`media_preview::view::compact`), decoded off the UI thread. The
/// path is still carried (for the click/focus messages below, which
/// identify the file, not its preview).
#[derive(Clone, Debug)]
pub struct ImageCell {
    path: PathBuf,
    preview: Preview,
    thumbnail_size: u32,
}

impl ImageCell {
    pub fn new<T: Into<PathBuf>>(path: T, preview: Preview, thumbnail_size: u32) -> Self {
        Self {
            path: path.into(),
            preview,
            thumbnail_size,
        }
    }
}
