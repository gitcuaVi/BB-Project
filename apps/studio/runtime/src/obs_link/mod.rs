//! Studio's link to OBS (11.05): connects over the loopback WebSocket and lowers the music bed
//! while a round result is being announced.
//!
//! The link never starts or stops a stream. It reacts to the announcing signal of the state
//! stream, so every way a voice can end (finished, failed, timed out, cancelled, muted, session
//! closed) restores the music. A journal on disk repairs the level if Studio dies while ducked.
//!
//! When OBS goes away the link keeps trying to reconnect with a growing delay. Every successful
//! connection first repairs a level the journal says may still be lowered.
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
const MAX_VERSION_CHARS: usize = 32;
/// OBS answers `ResourceNotFound` (600) for an input that does not exist.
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
    /// The connection was lost and Studio is retrying.
    pub is_reconnecting: bool,
    pub obs_version: Option<String>,
    pub music_input: Option<String>,
    pub error_code: Option<&'static str>,
    /// A restore did not complete: the music may still be lowered. It is restored as soon as
    /// OBS answers again. Not set during a normal announcement.
    pub restore_pending: bool,
}

#[derive(Debug, Default)]
struct Shared {
    is_connected: bool,
    is_reconnecting: bool,
    obs_version: Option<String>,
    music_input: Option<String>,
    error_code: Option<&'static str>,
    restore_pending: bool,
}

impl Shared {
    fn status(&self) -> ObsStatus {
        ObsStatus {
            is_connected: self.is_connected,
            is_reconnecting: self.is_reconnecting,
            obs_version: self.obs_version.clone(),
            music_input: self.music_input.clone(),
            error_code: self.error_code,
            restore_pending: self.restore_pending,
        }
    }
}

type SharedState = Arc<Mutex<Shared>>;
type MusicDucker = Ducker<Arc<ObsClient>>;
type CurrentDucker = Arc<Mutex<Arc<MusicDucker>>>;

fn update(shared: &SharedState, change: impl FnOnce(&mut Shared)) {
    change(&mut shared.lock().unwrap_or_else(PoisonError::into_inner));
}

/// Timing of the reconnect loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconnectPolicy {
    /// Wait before the first retry; doubles after every failure.
    pub first_delay: Duration,
    pub max_delay: Duration,
    /// How often an idle connection is checked, so a dead one is noticed before an
    /// announcement needs it.
    pub heartbeat: Duration,
}

impl Default for ReconnectPolicy {
    fn default() -> Self {
        Self {
            first_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(30),
            heartbeat: Duration::from_secs(10),
        }
    }
}

struct Active {
    current: CurrentDucker,
    cancel: watch::Sender<bool>,
    task: JoinHandle<()>,
}

pub struct ObsLink {
    journal: PathBuf,
    announcing: watch::Receiver<bool>,
    policy: ReconnectPolicy,
    active: tokio::sync::Mutex<Option<Active>>,
    shared: SharedState,
}

impl std::fmt::Debug for ObsLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ObsLink").finish_non_exhaustive()
    }
}

/// One live connection: the client (for heartbeats) and the ducker built on it.
struct Session {
    client: Arc<ObsClient>,
    ducker: Arc<MusicDucker>,
    version: String,
    restore_failure: Option<ObsLinkError>,
}

impl ObsLink {
    pub fn new(journal: PathBuf, announcing: watch::Receiver<bool>) -> Self {
        Self::with_policy(journal, announcing, ReconnectPolicy::default())
    }

    pub fn with_policy(
        journal: PathBuf,
        announcing: watch::Receiver<bool>,
        policy: ReconnectPolicy,
    ) -> Self {
        Self {
            journal,
            announcing,
            policy,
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
    /// signal and reconnects if OBS goes away. Replaces an existing connection. The first
    /// attempt reports its error to the caller; later ones are retried in the background.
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

        let session = establish(settings, password, &self.journal).await?;
        publish_session(&self.shared, &session, settings);
        let current: CurrentDucker = Arc::new(Mutex::new(session.ducker.clone()));
        let (cancel, cancelled) = watch::channel(false);
        let supervisor = Supervisor {
            settings: settings.clone(),
            password: password.cloned(),
            journal: self.journal.clone(),
            announcing: self.announcing.clone(),
            cancelled,
            shared: self.shared.clone(),
            current: current.clone(),
            policy: self.policy,
        };
        let task = tokio::spawn(supervisor.run(session));
        *active = Some(Active {
            current,
            cancel,
            task,
        });
        Ok(self.status())
    }

    /// Restores the music (best effort) and drops the connection. Stops any reconnecting.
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
            current,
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
        let ducker = current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let restored = restore_with_retry(&ducker).await.is_ok();
        update(&self.shared, |shared| shared.restore_pending = !restored);
    }
}

fn publish_session(shared: &SharedState, session: &Session, settings: &ObsSettings) {
    update(shared, |shared| {
        shared.is_connected = true;
        shared.is_reconnecting = false;
        shared.obs_version = Some(session.version.clone());
        shared.music_input = Some(settings.music_input().to_owned());
        shared.restore_pending = session.restore_failure.is_some();
        shared.error_code = session.restore_failure.as_ref().map(ObsLinkError::code);
    });
}

/// Opens a connection, checks the music input and repairs a level the journal says is lowered.
async fn establish(
    settings: &ObsSettings,
    password: Option<&ObsPassword>,
    journal: &std::path::Path,
) -> Result<Session, ObsLinkError> {
    let (client, version) = open_client(settings, password).await?;
    // Promise to duck only an input that exists.
    match client.input_volume_db(settings.music_input()).await {
        Ok(_) => {}
        Err(ObsError::Rejected {
            code: OBS_RESOURCE_NOT_FOUND,
        }) => return Err(ObsLinkError::InputNotFound),
        Err(error) => return Err(error.into()),
    }
    let ducker = Arc::new(Ducker::open(client.clone(), journal.to_path_buf())?);
    let restore_failure = ducker.restore().await.err().map(ObsLinkError::from);
    Ok(Session {
        client,
        ducker,
        version,
        restore_failure,
    })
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

fn is_lost(error: &ObsError) -> bool {
    matches!(
        error,
        ObsError::Closed | ObsError::Timeout | ObsError::Unreachable | ObsError::Protocol
    )
}

fn is_connection_lost(error: &DuckError) -> bool {
    matches!(error, DuckError::Obs(error) if is_lost(error))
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

enum Ended {
    Cancelled,
    Lost,
}

/// Owns the connection for as long as the link is connected: follows announcements, notices a
/// lost connection and reconnects with a growing delay.
struct Supervisor {
    settings: ObsSettings,
    /// Kept in memory for reconnecting; it never leaves this task.
    password: Option<ObsPassword>,
    journal: PathBuf,
    announcing: watch::Receiver<bool>,
    cancelled: watch::Receiver<bool>,
    shared: SharedState,
    current: CurrentDucker,
    policy: ReconnectPolicy,
}

impl Supervisor {
    async fn run(mut self, first: Session) {
        let mut session = first;
        loop {
            if matches!(self.follow(&session).await, Ended::Cancelled) {
                return;
            }
            let pending = session.ducker.has_pending_restore().await;
            update(&self.shared, |shared| {
                shared.is_connected = false;
                shared.is_reconnecting = true;
                shared.restore_pending = pending;
            });
            let Some(next) = self.reconnect().await else {
                return;
            };
            *self.current.lock().unwrap_or_else(PoisonError::into_inner) = next.ducker.clone();
            publish_session(&self.shared, &next, &self.settings);
            session = next;
        }
    }

    /// Retries until a connection is established. `None` when the link was disconnected.
    async fn reconnect(&mut self) -> Option<Session> {
        let mut delay = self.policy.first_delay;
        loop {
            tokio::select! {
                _ = self.cancelled.changed() => return None,
                () = tokio::time::sleep(delay) => {}
            }
            match establish(&self.settings, self.password.as_ref(), &self.journal).await {
                Ok(session) => return Some(session),
                Err(error) => {
                    update(&self.shared, |shared| {
                        shared.error_code = Some(error.code())
                    });
                    delay = (delay * 2).min(self.policy.max_delay);
                }
            }
        }
    }

    async fn follow(&mut self, session: &Session) -> Ended {
        loop {
            let is_announcing = *self.announcing.borrow_and_update();
            let result = if is_announcing {
                session
                    .ducker
                    .duck(self.settings.music_input(), self.settings.duck_db())
                    .await
                    .map(|_| ())
            } else {
                restore_with_retry(&session.ducker).await
            };
            match result {
                Ok(()) => update(&self.shared, |shared| {
                    shared.restore_pending = false;
                    shared.error_code = None;
                }),
                Err(error) => {
                    let lost = is_connection_lost(&error);
                    update(&self.shared, |shared| {
                        // A failed restore, or a duck that may have changed the level, leaves
                        // the journal in place; the next connection repairs it.
                        shared.restore_pending = true;
                        shared.error_code = Some(ObsLinkError::from(error).code());
                    });
                    if lost {
                        return Ended::Lost;
                    }
                }
            }
            if let Some(ended) = self.wait_for_change(session).await {
                return ended;
            }
        }
    }

    /// Waits for the next announcement change. Heartbeats run meanwhile. `None` means the
    /// signal changed; `Some` means the connection ended.
    async fn wait_for_change(&mut self, session: &Session) -> Option<Ended> {
        loop {
            tokio::select! {
                _ = self.cancelled.changed() => return Some(Ended::Cancelled),
                changed = self.announcing.changed() => {
                    return changed.is_err().then_some(Ended::Cancelled);
                }
                () = tokio::time::sleep(self.policy.heartbeat) => {
                    if matches!(session.client.version().await, Err(error) if is_lost(&error)) {
                        update(&self.shared, |shared| shared.error_code = Some("obs_closed"));
                        return Some(Ended::Lost);
                    }
                }
            }
        }
    }
}
