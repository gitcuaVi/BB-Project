//! Presentation metadata read from the last committed local Cloud catalog pages.

use super::{CatalogError, StudioVersion, is_opaque_id};
use live_quiz_persistence_sqlite::LocalDatabase;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
pub struct CloudPackOption {
    pub package_id: String,
    pub game_pack_id: String,
    pub game_pack_version: String,
    pub is_deprecated: bool,
    pub is_installed: bool,
    pub requires_studio_update: bool,
}

#[derive(Debug, Serialize)]
pub struct CloudPackPage {
    pub packs: Vec<CloudPackOption>,
    pub next_after: Option<String>,
}

/// Read from SQLite on a blocking worker. `after` is a local package ID, never a Cloud token.
pub fn cached_catalog_page(
    database_path: &Path,
    cloud_origin: &str,
    studio_version: StudioVersion,
    after: Option<&str>,
) -> Result<CloudPackPage, CatalogError> {
    if after.is_some_and(|id| !is_opaque_id(id)) {
        return Err(CatalogError::InvalidCursor);
    }
    let page = LocalDatabase::open(database_path)
        .and_then(|mut database| database.catalog_pack_page(cloud_origin, after))
        .map_err(CatalogError::Persistence)?;
    let packs = page
        .packs
        .into_iter()
        .map(|pack| {
            let minimum = StudioVersion::parse(&pack.minimum_studio_version)
                .ok_or(CatalogError::InvalidPage)?;
            Ok(CloudPackOption {
                package_id: pack.package_id,
                game_pack_id: pack.game_pack_id,
                game_pack_version: pack.game_pack_version,
                is_deprecated: pack.is_deprecated,
                is_installed: pack.is_installed,
                requires_studio_update: studio_version < minimum,
            })
        })
        .collect::<Result<Vec<_>, CatalogError>>()?;
    Ok(CloudPackPage {
        packs,
        next_after: page.next_after,
    })
}

#[cfg(test)]
mod tests;
