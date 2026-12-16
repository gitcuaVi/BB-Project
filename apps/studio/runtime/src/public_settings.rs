//! Public (non-secret) Studio settings stored in the local database.

use crate::StudioRuntime;
use live_quiz_persistence_sqlite::LocalDatabase;
pub use live_quiz_persistence_sqlite::{PersistenceError, settings::PublicSettings};

impl StudioRuntime {
    /// Run on a blocking thread.
    pub fn public_settings(&self) -> Result<PublicSettings, PersistenceError> {
        LocalDatabase::open(&self.database_path)?.public_settings()
    }

    /// Run on a blocking thread. Returns the stored values after the save.
    pub fn save_public_settings(
        &self,
        settings: PublicSettings,
    ) -> Result<PublicSettings, PersistenceError> {
        let mut database = LocalDatabase::open(&self.database_path)?;
        database.save_public_settings(settings)?;
        database.public_settings()
    }
}
