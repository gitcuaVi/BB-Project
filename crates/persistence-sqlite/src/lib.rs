//! Local SQLite adapter. SQL types stay here; domain owns game rules (02.01–02.04).

pub mod catalog;
pub mod diagnostics;
mod error;
mod event_log;
mod idempotency;
mod migrations;
pub mod pack_selection;
pub mod package_cache;
pub mod privacy;
mod recovery;
mod repository;
mod rounds;
mod runtime_recovery;
pub mod session_images;
mod sessions;
pub mod settings;
mod snapshots;

pub use error::PersistenceError;
pub use migrations::LATEST_SCHEMA_VERSION;

use rusqlite::Connection;
use std::path::Path;
use std::time::Duration;

/// Blocking connection; call from the persistence worker, never an async executor thread.
#[derive(Debug)]
pub struct LocalDatabase {
    connection: Connection,
}

impl LocalDatabase {
    /// Opens/creates a local file and upgrades it. Never automatically downgrades.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PersistenceError> {
        let connection = Connection::open(path)
            .map_err(|source| PersistenceError::sql("open local database", source))?;
        Self::initialize(connection)
    }

    pub fn in_memory() -> Result<Self, PersistenceError> {
        let connection = Connection::open_in_memory()
            .map_err(|source| PersistenceError::sql("open memory database", source))?;
        Self::initialize(connection)
    }

    fn initialize(mut connection: Connection) -> Result<Self, PersistenceError> {
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(|source| PersistenceError::sql("set busy timeout", source))?;
        connection
            .pragma_update(None, "foreign_keys", true)
            .map_err(|source| PersistenceError::sql("enable foreign keys", source))?;
        connection
            .pragma_update(None, "secure_delete", true)
            .map_err(|source| PersistenceError::sql("enable secure deletion", source))?;
        migrations::migrate_to(&mut connection, LATEST_SCHEMA_VERSION)?;
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .map_err(|source| PersistenceError::sql("enable WAL", source))?;
        connection
            .pragma_update(None, "synchronous", "FULL")
            .map_err(|source| PersistenceError::sql("set durable writes", source))?;
        Ok(Self { connection })
    }

    pub fn schema_version(&self) -> Result<u32, PersistenceError> {
        migrations::current_version(&self.connection)
    }

    /// Explicit schema maintenance. A lower target drops tables and their contents.
    /// Callers must arrange backup/authorization before using this for a real database.
    pub fn migrate_to(&mut self, target: u32) -> Result<(), PersistenceError> {
        migrations::migrate_to(&mut self.connection, target)
    }
}

#[cfg(test)]
mod tests;
