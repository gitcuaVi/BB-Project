//! Support bundle: one readable JSON file with the state of Studio, for a person to review and
//! send by hand (08.06). Studio never uploads it.
//!
//! Every field is copied from a typed status, so a comment, viewer, question or secret has no way
//! in. The log is the only free text: it is redacted again and user folder names are masked.

use crate::{
    StudioMode, StudioRuntime,
    browser_source::BrowserSourceHealth,
    obs_link::ObsStatus,
    platform_readiness::Platform,
    preflight::PreflightReport,
    public_settings::write_replacing,
    redaction::{mask_user_folder, redact},
    sources::ConnectorStatus,
    youtube_live::LiveStatus,
};
use live_quiz_persistence_sqlite::{
    LocalDatabase, PersistenceError, diagnostics::StateTransitions,
};
use serde::Serialize;
use std::{
    fmt,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const BUNDLE_FORMAT: &str = "live-quiz-studio.support-bundle";
pub const BUNDLE_VERSION: u32 = 1;
/// Only the end of the log is exported; the file on disk keeps growing.
const MAX_LOG_BYTES: u64 = 256 * 1024;

/// What only the desktop host knows.
#[derive(Debug)]
pub struct HostFacts {
    pub app_version: &'static str,
    pub is_debug_build: bool,
    pub os_version: String,
    pub mode: StudioMode,
    pub obs: Option<ObsStatus>,
    pub youtube: Option<LiveStatus>,
    pub log_path: Option<PathBuf>,
}

/// Runtime state copied under the runtime lock. Reading the database and the log happens later,
/// so a slow disk does not hold up the round controls.
#[derive(Debug)]
pub struct RuntimeFacts {
    database_path: PathBuf,
    preflight: PreflightReport,
    platforms: Vec<PlatformView>,
    connectors: Vec<ConnectorStatus>,
    browser_source: BrowserSourceHealth,
}

#[derive(Debug, Serialize)]
struct PlatformView {
    platform: Platform,
    is_ready: bool,
}

#[derive(Debug, Serialize)]
struct AppView {
    version: &'static str,
    is_debug_build: bool,
    is_simulator: bool,
    architecture: &'static str,
}

#[derive(Debug, Serialize)]
struct OsView {
    name: &'static str,
    version: String,
}

/// The name of the music input is chosen by the person, so only its presence is reported.
#[derive(Debug, Serialize)]
struct ObsView {
    is_connected: bool,
    is_reconnecting: bool,
    obs_version: Option<String>,
    has_music_input: bool,
    error_code: Option<&'static str>,
    restore_pending: bool,
}

impl From<ObsStatus> for ObsView {
    fn from(status: ObsStatus) -> Self {
        Self {
            is_connected: status.is_connected,
            is_reconnecting: status.is_reconnecting,
            obs_version: status.obs_version,
            has_music_input: status.music_input.is_some(),
            error_code: status.error_code,
            restore_pending: status.restore_pending,
        }
    }
}

/// A part that could not be read. The rest of the bundle is still useful.
#[derive(Debug, Serialize)]
struct MissingSection {
    section: &'static str,
    error_code: &'static str,
    detail: String,
}

#[derive(Debug, Serialize)]
pub struct SupportBundle {
    format: &'static str,
    version: u32,
    /// Same clock and unit as the first column of the log.
    created_at_unix_seconds: u64,
    app: AppView,
    os: OsView,
    preflight: PreflightReport,
    platforms: Vec<PlatformView>,
    connectors: Vec<ConnectorStatus>,
    browser_source: BrowserSourceHealth,
    obs: Option<ObsView>,
    youtube: Option<LiveStatus>,
    transitions: StateTransitions,
    log: Vec<String>,
    missing_sections: Vec<MissingSection>,
}

#[derive(Debug)]
pub enum SupportBundleError {
    Encode(serde_json::Error),
    Write(io::Error),
}

impl fmt::Display for SupportBundleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encode(error) => write!(formatter, "encode support bundle: {error}"),
            Self::Write(error) => write!(formatter, "write support bundle: {error}"),
        }
    }
}

impl std::error::Error for SupportBundleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Encode(error) => Some(error),
            Self::Write(error) => Some(error),
        }
    }
}

impl StudioRuntime {
    pub fn support_facts(&self) -> RuntimeFacts {
        RuntimeFacts {
            database_path: self.database_path.clone(),
            preflight: self.preflight(),
            platforms: self
                .platform_readiness()
                .listed()
                .into_iter()
                .map(|(platform, is_ready)| PlatformView { platform, is_ready })
                .collect(),
            connectors: self.sources(),
            browser_source: self.browser_source_health(),
        }
    }
}

impl SupportBundle {
    /// Run on a blocking thread.
    pub fn collect(runtime: RuntimeFacts, host: HostFacts) -> Self {
        let (transitions, missing_transitions) = section(
            "transitions",
            "local_database_unreadable",
            read_transitions(&runtime.database_path),
        );
        let (log, missing_log) = section(
            "log",
            "log_unreadable",
            host.log_path
                .as_deref()
                .ok_or(io::ErrorKind::NotFound.into())
                .and_then(read_log_tail),
        );
        Self {
            format: BUNDLE_FORMAT,
            version: BUNDLE_VERSION,
            created_at_unix_seconds: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            app: AppView {
                version: host.app_version,
                is_debug_build: host.is_debug_build,
                is_simulator: host.mode.is_simulator(),
                architecture: std::env::consts::ARCH,
            },
            os: OsView {
                name: std::env::consts::OS,
                version: host.os_version,
            },
            preflight: runtime.preflight,
            platforms: runtime.platforms,
            connectors: runtime.connectors,
            browser_source: runtime.browser_source,
            obs: host.obs.map(ObsView::from),
            youtube: host.youtube,
            transitions,
            log,
            missing_sections: missing_transitions.into_iter().chain(missing_log).collect(),
        }
    }

    /// Sections that could not be read: a stable code and the cause, for the Studio log.
    pub fn missing(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.missing_sections
            .iter()
            .map(|part| (part.error_code, part.detail.as_str()))
    }

    /// `path` comes from the person's save dialog.
    pub fn write_to(&self, path: &Path) -> Result<(), SupportBundleError> {
        let bytes = serde_json::to_vec_pretty(self).map_err(SupportBundleError::Encode)?;
        write_replacing(path, &bytes).map_err(SupportBundleError::Write)
    }
}

fn section<T: Default, E: fmt::Display>(
    section: &'static str,
    error_code: &'static str,
    result: Result<T, E>,
) -> (T, Option<MissingSection>) {
    match result {
        Ok(value) => (value, None),
        Err(error) => (
            T::default(),
            Some(MissingSection {
                section,
                error_code,
                detail: mask_user_folder(&redact(&error.to_string())),
            }),
        ),
    }
}

fn read_transitions(database: &Path) -> Result<StateTransitions, PersistenceError> {
    LocalDatabase::open(database)?.state_transitions()
}

fn read_log_tail(path: &Path) -> io::Result<Vec<String>> {
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(MAX_LOG_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(MAX_LOG_BYTES).read_to_end(&mut bytes)?;
    // The first line is cut unless the whole file was read; a cut line could hide the key that
    // marks a secret from the redaction.
    let cut_lines = usize::from(start > 0);
    Ok(String::from_utf8_lossy(&bytes)
        .lines()
        .skip(cut_lines)
        .map(|line| mask_user_folder(&redact(line)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn the_log_is_redacted_again_and_user_folders_are_masked() -> TestResult {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("studio.log");
        std::fs::write(
            &path,
            "1 token=abc123 sent\n2 open C:\\Users\\Nguyen Van A\\AppData\\local.sqlite failed\n",
        )?;
        assert_eq!(
            read_log_tail(&path)?,
            [
                "1 token=[redacted] sent",
                "2 open C:\\Users\\[user]\\AppData\\local.sqlite failed"
            ]
        );
        Ok(())
    }

    #[test]
    fn a_long_log_keeps_the_end_and_drops_the_cut_line() -> TestResult {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("studio.log");
        let secret = "s".repeat(usize::try_from(MAX_LOG_BYTES)?);
        std::fs::write(&path, format!("1 token={secret}\n2 kept\n"))?;
        assert_eq!(read_log_tail(&path)?, ["2 kept"]);
        Ok(())
    }
}
