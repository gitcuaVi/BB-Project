//! Public (non-secret) Studio settings stored in the local database.

use crate::StudioRuntime;
use live_quiz_persistence_sqlite::LocalDatabase;
pub use live_quiz_persistence_sqlite::{PersistenceError, settings::PublicSettings};
use serde::Serialize;
use std::{fmt, io, path::Path};

pub const EXPORT_FORMAT: &str = "live-quiz-studio.public-settings";
pub const EXPORT_VERSION: u32 = 1;

/// The whole export. It is built only from `PublicSettings`, so a secret cannot be added to it.
#[derive(Serialize)]
struct SettingsExport {
    format: &'static str,
    version: u32,
    settings: PublicSettings,
}

#[derive(Debug)]
pub enum SettingsExportError {
    Storage(PersistenceError),
    Encode(serde_json::Error),
    Write(io::Error),
}

impl fmt::Display for SettingsExportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => write!(formatter, "read settings for export: {error}"),
            Self::Encode(error) => write!(formatter, "encode settings export: {error}"),
            Self::Write(error) => write!(formatter, "write settings export: {error}"),
        }
    }
}

impl std::error::Error for SettingsExportError {}

/// Pretty JSON for a settings file.
pub fn export_document(settings: PublicSettings) -> Result<Vec<u8>, SettingsExportError> {
    let document = SettingsExport {
        format: EXPORT_FORMAT,
        version: EXPORT_VERSION,
        settings,
    };
    serde_json::to_vec_pretty(&document).map_err(SettingsExportError::Encode)
}

/// Writes next to the target, then renames, so a failed write never leaves a partial file.
pub(crate) fn write_replacing(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut staging = path.as_os_str().to_owned();
    staging.push(".partial");
    let staging = Path::new(&staging);
    let result = std::fs::write(staging, bytes).and_then(|()| std::fs::rename(staging, path));
    if result.is_err() {
        // Best effort: the staging file may not exist, and the original error is what matters.
        let _ = std::fs::remove_file(staging);
    }
    result
}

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

    /// Run on a blocking thread. Secrets and the pack selection are untouched.
    pub fn reset_public_settings(&self) -> Result<PublicSettings, PersistenceError> {
        LocalDatabase::open(&self.database_path)?.reset_public_settings()
    }

    /// Run on a blocking thread. `path` comes from the user's save dialog.
    pub fn export_public_settings(&self, path: &Path) -> Result<(), SettingsExportError> {
        let settings = self
            .public_settings()
            .map_err(SettingsExportError::Storage)?;
        write_replacing(path, &export_document(settings)?).map_err(SettingsExportError::Write)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn export_holds_only_the_format_header_and_public_fields()
    -> Result<(), Box<dyn std::error::Error>> {
        let document: Value =
            serde_json::from_slice(&export_document(PublicSettings::new(40, 0, 24)?)?)?;
        assert_eq!(
            document,
            json!({
                "format": "live-quiz-studio.public-settings",
                "version": 1,
                "settings": {
                    "audio_volume_percent": 40,
                    "raw_comment_retention_hours": 0,
                    "completed_session_retention_hours": 24
                }
            })
        );
        let settings: PublicSettings = serde_json::from_value(document["settings"].clone())?;
        assert_eq!(settings, PublicSettings::new(40, 0, 24)?);
        Ok(())
    }

    #[test]
    fn a_failed_write_leaves_no_partial_file() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let missing_parent = directory.path().join("missing").join("settings.json");
        assert!(write_replacing(&missing_parent, b"{}").is_err());
        let target = directory.path().join("settings.json");
        std::fs::write(&target, b"old")?;
        write_replacing(&target, b"new")?;
        assert_eq!(std::fs::read(&target)?, b"new");
        assert_eq!(std::fs::read_dir(directory.path())?.count(), 1);
        Ok(())
    }
}
