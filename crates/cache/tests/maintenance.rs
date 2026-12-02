// Cache-footprint and manual-prune integration tests (RFC 016).

#[path = "helpers.rs"]
#[allow(dead_code)]
mod helpers;

#[path = "maintenance/footprint.rs"]
mod footprint;
#[path = "maintenance/prune.rs"]
mod prune;

use std::path::Path;

use arama_cache::{CacheConfig, CacheMaintenance, DbLocation};

fn maintenance(db: &tempfile::NamedTempFile, thumb_dir: &Path) -> CacheMaintenance {
    CacheMaintenance::as_session(CacheConfig {
        db_location: DbLocation::Custom(db.path().to_path_buf()),
        read_conns: 2,
        thumbnail_dir: Some(thumb_dir.to_path_buf()),
    })
    .unwrap()
}
