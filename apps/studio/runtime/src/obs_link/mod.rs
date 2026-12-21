//! Studio's link to OBS (11.05): connects over the loopback WebSocket and lowers the music bed
//! while a round result is being announced.
//!
//! The link never starts or stops a stream. It reacts to the announcing signal of the state
//! stream, so every way a voice can end (finished, failed, timed out, cancelled, muted, session
//! closed) restores the music. A journal on disk repairs the level if Studio dies while ducked.
mod settings;
#[cfg(test)]
mod tests;

pub use live_quiz_obs_integration::ObsPassword as ObsWebSocketPassword;
pub use settings::{DEFAULT_DUCK_DB, DEFAULT_PORT, ObsSettings, ObsSettingsStore, SettingsError};

use live_quiz_obs_integration::{
    AudioMixer, DuckError, Ducker, ObsClient, ObsEndpoint, ObsError, ObsPassword,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const RESTORE_ATTEMPTS: u32 = 3;
const RESTORE_RETRY: Duration = Duration::from_millis(500);
const STOP_GRACE: Duration = Duration::from_secs(7);
/// OBS answers `ResourceNotFound` (600) for an input that does not exist.
const MAX_VERSION_CHARS: usize = 32;
const OBS_RESOURCE_NOT_FOUND: u16 = 600;

/// The OBS WebSocket password from the credential vault, ready to authenticate.
pub fn password_from(value: &crate::secret::SecretValue) -> Option<ObsPassword> {
    ObsPassword::new(value.expose()).ok()
}

pub fn journal_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("obs-duck-journal.json")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObsLinkError {
    Busy,
    InvalidSettings,
    InputNotFound,
    Journal,
    Obs(ObsError),
}

impl ObsLinkError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Busy => "obs_busy",
            Self::InvalidSettings => "obs_settings_invalid",
            Self::InputNotFound => "obs_input_not_found",
            Self::Journal => "obs_duck_journal",
            Self::Obs(error) => error.code(),
        }
    }
}

impl std::fmt::Display for ObsLinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for ObsLinkError {}

impl From<ObsError> for ObsLinkError {
    fn from(error: ObsError) -> Self {
        Self::Obs(error)
    }
}

impl From<DuckError> for ObsLinkError {
    fn from(error: DuckError) -> Self {
        match error {
            DuckError::Obs(error) => Self::Obs(error),
            DuckError::Journal => Self::Journal,
            DuckError::InvalidLevel => Self::InvalidSettings,
        }
    }
}

/// What the window may know. No password, no journal contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ObsStatus {
    pub is_connected: bool,
    pub obs_version: Option<String>,
    pub music_input: Option<String>,
    pub error_code: Option<&'static str>,
    /// A restore did not complete: the music may still be lowered. It is restored on the next
    /// connection, or when OBS answers again. Not set during a normal announcement.
    pub restore_pending: bool,
}

#[derive(Debug, Default)]
struct Shared {
    is_connected: bool,
    obs_version: Option<String>,
    music_input: Option<String>,
    error_code: Option<&'static str>,
    restore_pending: bool,
}

impl Shared {
    fn status(&self) -> ObsStatus {
        ObsStatus {
            is_connected: self.is_connected,
            obs_version: self.obs_version.clone(),
            music_input: self.music_input.clone(),
            error_code: self.error_code,
            restore_pending: self.restore_pending,
        }
    }
}

type SharedState = Arc<Mutex<Shared>>;
type MusicDucker = Ducker<Arc<ObsClient>>;

fn update(shared: &SharedState, change: impl FnOnce(&mut Shared)) {
    change(&mut shared.lock().unwrap_or_else(PoisonError::into_inner));
}

struct Active {
    ducker: Arc<MusicDucker>,
    cancel: watch::Sender<bool>,
    task: JoinHandle<()>,
}

pub struct ObsLink {
    journal: PathBuf,
    announcing: watch::Receiver<bool>,
    active: tokio::sync::Mutex<Option<Active>>,
    shared: SharedState,
}

impl std::fmt::Debug for ObsLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ObsLink").finish_non_exhaustive()
    }
}

impl ObsLink {
    pub fn new(journal: PathBuf, announcing: watch::Receiver<bool>) -> Self {
        Self {
            journal,
            announcing,
            active: tokio::sync::Mutex::new(None),
            shared: Arc::new(Mutex::new(Shared::default())),
        }
    }

    pub fn status(&self) -> ObsStatus {
        self.shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .status()
    }

    /// Connects, repairs any music level left lowered by a crash, then follows the announcing
    /// signal. Replaces an existing connection.
    pub async fn connect(
        &self,
        settings: &ObsSettings,
        password: Option<&ObsPassword>,
    ) -> Result<ObsStatus, ObsLinkError> {
        let mut active = self.active.try_lock().map_err(|_| ObsLinkError::Busy)?;
        self.stop(&mut active).await;
        update(&self.shared, |shared| {
            *shared = Shared {
                restore_pending: shared.restore_pending,
                ..Shared::default()
            }
        });

        let (client, version) = open_client(settings, password).await?;
        // Promise to duck only an input that exists.
        match client.input_volume_db(settings.music_input()).await {
            Ok(_) => {}
            Err(ObsError::Rejected {
                code: OBS_RESOURCE_NOT_FOUND,
            }) => return Err(ObsLinkError::InputNotFound),
            Err(error) => return Err(error.into()),
        }
        let ducker = Arc::new(Ducker::open(client, self.journal.clone())?);
        let restore_failure = ducker.restore().await.err();
        update(&self.shared, |shared| {
            shared.is_connected = true;
            shared.obs_version = Some(version);
            shared.music_input = Some(settings.music_input().to_owned());
            shared.restore_pending = restore_failure.is_some();
            shared.error_code = restore_failure.map(|error| ObsLinkError::from(error).code());
        });
        let (cancel, cancelled) = watch::channel(false);
        let task = tokio::spawn(follow_announcements(
            ducker.clone(),
            self.announcing.clone(),
            cancelled,
            settings.clone(),
            self.shared.clone(),
        ));
        *active = Some(Active {
            ducker,
            cancel,
            task,
        });
        Ok(self.status())
    }

    /// Restores the music (best effort) and drops the connection.
    pub async fn disconnect(&self) -> ObsStatus {
        let mut active = self.active.lock().await;
        self.stop(&mut active).await;
        update(&self.shared, |shared| {
            let restore_pending = shared.restore_pending;
            *shared = Shared {
                restore_pending,
                ..Shared::default()
            };
        });
        self.status()
    }

    /// Like [`Self::disconnect`], but gives up waiting after `limit`. Returns whether it finished.
    pub async fn disconnect_within(&self, limit: Duration) -> bool {
        tokio::time::timeout(limit, self.disconnect()).await.is_ok()
    }

    async fn stop(&self, active: &mut Option<Active>) {
        let Some(Active {
            ducker,
            cancel,
            mut task,
        }) = active.take()
        else {
            return;
        };
        let _ = cancel.send(true);
        if tokio::time::timeout(STOP_GRACE, &mut task).await.is_err() {
            // Aborting mid-duck is safe: the journal was written before any level changed.
            task.abort();
        }
        let restored = restore_with_retry(&ducker).await.is_ok();
        update(&self.shared, |shared| shared.restore_pending = !restored);
    }
}

/// Repairs a music level that a previous run left lowered. Needs saved settings; with no
/// journal it does not touch OBS. Returns whether a level was restored.
pub async fn recover_pending_duck(
    journal: PathBuf,
    settings: &ObsSettings,
    password: Option<&ObsPassword>,
) -> Result<bool, ObsLinkError> {
    if !journal.exists() {
        return Ok(false);
    }
    let (client, _) = open_client(settings, password).await?;
    let ducker = Ducker::open(client, journal)?;
    // Unattended: only repair the input this Studio is set up to duck. A journal that names
    // anything else waits for the person to connect, which restores it explicitly.
    match ducker.pending_input().await {
        None => return Ok(false),
        Some(input) if input != settings.music_input() => return Err(ObsLinkError::Journal),
        Some(_) => {}
    }
    ducker.restore().await?;
    Ok(true)
}

async fn open_client(
    settings: &ObsSettings,
    password: Option<&ObsPassword>,
) -> Result<(Arc<ObsClient>, String), ObsLinkError> {
    let endpoint = ObsEndpoint::loopback(settings.port());
    let client = Arc::new(ObsClient::connect(&endpoint, password, CONNECT_TIMEOUT).await?);
    // The version string comes from OBS and is shown in the window: bound it.
    let version = client
        .version()
        .await?
        .obs
        .chars()
        .filter(char::is_ascii_graphic)
        .take(MAX_VERSION_CHARS)
        .collect();
    Ok((client, version))
}

fn is_connection_lost(error: &DuckError) -> bool {
    matches!(
        error,
        DuckError::Obs(
            ObsError::Closed | ObsError::Timeout | ObsError::Unreachable | ObsError::Protocol
        )
    )
}

async fn restore_with_retry<M: AudioMixer>(ducker: &Ducker<M>) -> Result<(), DuckError> {
    let mut attempt = 1;
    loop {
        match ducker.restore().await {
            Ok(_) => return Ok(()),
            Err(error) if attempt >= RESTORE_ATTEMPTS || is_connection_lost(&error) => {
                return Err(error);
            }
            Err(_) => {
                attempt += 1;
                tokio::time::sleep(RESTORE_RETRY).await;
            }
        }
    }
}

async fn follow_announcements(
    ducker: Arc<MusicDucker>,
    mut announcing: watch::Receiver<bool>,
    mut cancelled: watch::Receiver<bool>,
    settings: ObsSettings,
    shared: SharedState,
) {
    loop {
        let is_announcing = *announcing.borrow_and_update();
        let result = if is_announcing {
            ducker
                .duck(settings.music_input(), settings.duck_db())
                .await
                .map(|_| ())
        } else {
            restore_with_retry(&ducker).await
        };
        match result {
            Ok(()) => update(&shared, |shared| {
                shared.restore_pending = false;
                shared.error_code = None;
            }),
            Err(error) => {
                let lost = is_connection_lost(&error);
                update(&shared, |shared| {
                    // A failed restore, or a duck that may have changed the level, leaves the
                    // journal in place; the next connection repairs it.
                    shared.restore_pending = true;
                    shared.error_code = Some(ObsLinkError::from(error).code());
                    shared.is_connected &= !lost;
                });
                if lost {
                    return;
                }
            }
        }
        tokio::select! {
            _ = cancelled.changed() => return,
            changed = announcing.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}
