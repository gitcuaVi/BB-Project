//! Non-secret OBS link settings, kept in a small JSON file in the Studio data directory.
//! The WebSocket password is a secret and lives in the credential vault instead.
use live_quiz_obs_integration::{MAX_VOLUME_DB, MIN_VOLUME_DB};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DEFAULT_PORT: u16 = 4455;
pub const DEFAULT_DUCK_DB: f64 = -25.0;
const MAX_INPUT_NAME_BYTES: usize = 256;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObsSettings {
    port: u16,
    music_input: String,
    duck_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsError {
    Invalid,
    Storage,
}

impl SettingsError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Invalid => "obs_settings_invalid",
            Self::Storage => "obs_settings_storage",
        }
    }
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for SettingsError {}

impl ObsSettings {
    pub fn new(port: u16, music_input: &str, duck_db: f64) -> Result<Self, SettingsError> {
        let music_input = music_input.trim();
        let valid = port != 0
            && !music_input.is_empty()
            && music_input.len() <= MAX_INPUT_NAME_BYTES
            && !music_input.chars().any(char::is_control)
            && duck_db.is_finite()
            && (MIN_VOLUME_DB..=0.0).contains(&duck_db)
            && duck_db <= MAX_VOLUME_DB;
        if !valid {
            return Err(SettingsError::Invalid);
        }
        Ok(Self {
            port,
            music_input: music_input.to_owned(),
            duck_db,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn music_input(&self) -> &str {
        &self.music_input
    }

    pub fn duck_db(&self) -> f64 {
        self.duck_db
    }
}

#[derive(Debug, Clone)]
pub struct ObsSettingsStore {
    path: PathBuf,
}

impl ObsSettingsStore {
    pub fn in_directory(directory: &Path) -> Self {
        Self {
            path: directory.join("obs-settings.json"),
        }
    }

    pub fn load(&self) -> Result<Option<ObsSettings>, SettingsError> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(SettingsError::Storage),
        };
        let stored: ObsSettings =
            serde_json::from_str(&text).map_err(|_| SettingsError::Storage)?;
        // Re-validate: the file is outside the process and may have been edited.
        ObsSettings::new(stored.port, &stored.music_input, stored.duck_db).map(Some)
    }

    pub fn save(&self, settings: &ObsSettings) -> Result<(), SettingsError> {
        let staging = self.path.with_extension("json.partial");
        let body = serde_json::to_vec_pretty(settings).map_err(|_| SettingsError::Storage)?;
        let write = || -> std::io::Result<()> {
            use std::io::Write;
            let mut file = std::fs::File::create(&staging)?;
            file.write_all(&body)?;
            file.sync_all()?;
            std::fs::rename(&staging, &self.path)
        };
        write().map_err(|_| {
            // The original error is what matters; the staging file may not exist.
            let _ = std::fs::remove_file(&staging);
            SettingsError::Storage
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_every_field() {
        assert!(ObsSettings::new(4455, " Music ", -25.0).is_ok());
        assert_eq!(
            ObsSettings::new(4455, " Music ", -25.0).map(|s| s.music_input().to_owned()),
            Ok("Music".to_owned())
        );
        for (port, input, db) in [
            (0, "Music", -25.0),
            (4455, "", -25.0),
            (4455, "  ", -25.0),
            (4455, "bad\nname", -25.0),
            (4455, "Music", f64::NAN),
            (4455, "Music", 3.0),
            (4455, "Music", -101.0),
        ] {
            assert_eq!(
                ObsSettings::new(port, input, db),
                Err(SettingsError::Invalid),
                "{port} {input:?} {db}"
            );
        }
        assert!(ObsSettings::new(4455, &"x".repeat(257), -25.0).is_err());
    }

    #[test]
    fn saves_loads_and_rejects_a_hand_edited_file() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let store = ObsSettingsStore::in_directory(directory.path());
        assert_eq!(store.load(), Ok(None));
        let settings = ObsSettings::new(4466, "Music bed", -20.0)?;
        store.save(&settings)?;
        assert_eq!(store.load(), Ok(Some(settings)));
        assert_eq!(std::fs::read_dir(directory.path())?.count(), 1);
        std::fs::write(
            directory.path().join("obs-settings.json"),
            r#"{"port":4466,"music_input":"Music","duck_db":999}"#,
        )?;
        assert_eq!(store.load(), Err(SettingsError::Invalid));
        std::fs::write(directory.path().join("obs-settings.json"), "not json")?;
        assert_eq!(store.load(), Err(SettingsError::Storage));
        Ok(())
    }
}
