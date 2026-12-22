//! Read access to question images of the session that is being played.

use crate::{LocalDatabase, PersistenceError};
use rusqlite::OptionalExtension;

/// Bytes were checksum-verified against the signed manifest before they were cached.
#[derive(PartialEq, Eq)]
pub struct SessionImage {
    pub media_type: String,
    pub content: Vec<u8>,
}

impl std::fmt::Debug for SessionImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionImage")
            .field("media_type", &self.media_type)
            .field("size_bytes", &self.content.len())
            .finish()
    }
}

impl LocalDatabase {
    /// Only images in the package pinned by the unfinished session; everything else is `None`.
    pub fn open_session_image(
        &self,
        asset_id: &str,
    ) -> Result<Option<SessionImage>, PersistenceError> {
        self.connection
            .query_row(
                "SELECT a.media_type, a.content
                 FROM live_sessions s JOIN package_assets a USING(package_id)
                 WHERE s.session_state IN ('active','paused') AND a.asset_id=?1
                   AND a.media_type IN ('image/png','image/jpeg','image/webp')
                 LIMIT 1",
                [asset_id],
                |row| {
                    Ok(SessionImage {
                        media_type: row.get(0)?,
                        content: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(|source| PersistenceError::sql("read session image", source))
    }
}
