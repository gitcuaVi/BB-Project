//! Reading a YouTube live chat into the Engine (09.05).
//!
//! `YoutubeLive` starts the game session for the selected pack, then runs the connector's chat
//! loop on a task: every comment is normalized, stamped by the Engine's clock and ingested with
//! durable dedup. The Engine alone decides who answered correctly and who was fastest.

mod sink;
mod token_source;

pub use token_source::CachedTokens;

use crate::{secret::SecretStore, youtube_connection::OAuthClient};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use live_quiz_connector_core::{BackoffPolicy, ConnectorErrorCode, ConnectorHealth, LiveReference};
use live_quiz_connector_youtube::{
    ChatTransport, YouTubeConnector,
    chat_transport::HttpChatTransport,
    discovery::LiveChat,
    runner::{
        DEFAULT_DAILY_QUOTA_UNITS, LIST_CALL_QUOTA_UNITS, RunnerEnv, StopReason, run_live_chat,
    },
};
use live_quiz_game_engine::{CommandId, GamePackId, PackVersion};
use live_quiz_local_api::commands::{NativeEventIngress, NativeSessionControl, NativeSessionError};
use live_quiz_local_api::sync::StateStream;
use live_quiz_persistence_sqlite::{LocalDatabase, PersistenceError};
use ring::rand::{SecureRandom, SystemRandom};
use serde::Serialize;
use sink::EngineSink;
use std::{
    fmt,
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::sync::watch;

/// The chat transport for the real YouTube API. Access tokens come from the refresh token in the
/// vault and are renewed as they expire.
pub fn google_chat_transport<S>(
    secrets: Arc<S>,
    oauth: Arc<OAuthClient>,
) -> Result<HttpChatTransport<CachedTokens<S, OAuthClient>>, LiveError>
where
    S: SecretStore + 'static,
{
    HttpChatTransport::google(CachedTokens::new(secrets, oauth)).map_err(|_| LiveError::Transport)
}

/// What the chat loop needs from the running Studio, handed out by `StudioRuntime`.
#[derive(Debug, Clone)]
pub struct LiveParts {
    pub(crate) control: NativeSessionControl,
    pub(crate) ingress: NativeEventIngress,
    pub(crate) database_path: PathBuf,
    /// Where this source's health is published for the Overlay and the Studio source panel.
    pub(crate) state: StateStream,
}

#[derive(Debug)]
pub enum LiveError {
    /// A chat is already being read.
    Busy,
    NoPack,
    InvalidChat,
    /// The HTTP client for the chat transport could not be built.
    Transport,
    CommandId,
    Command(NativeSessionError),
    Storage(PersistenceError),
    Worker,
}

impl LiveError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Busy => "youtube_live_busy",
            Self::NoPack | Self::Command(NativeSessionError::Rejected("game_pack_unavailable")) => {
                "youtube_live_pack_unavailable"
            }
            Self::InvalidChat => "youtube_live_invalid_chat",
            Self::Transport => "youtube_live_transport_unavailable",
            Self::Command(NativeSessionError::PreflightBlocked) => "youtube_live_preflight_blocked",
            Self::Storage(_) | Self::Worker => "youtube_live_storage_error",
            Self::CommandId | Self::Command(_) => "youtube_live_command_failed",
        }
    }
}

impl fmt::Display for LiveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for LiveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LivePhase {
    Idle,
    Starting,
    Running,
    /// The live ended on YouTube; every comment was handed over.
    Ended,
    /// The person stopped reading the chat.
    Stopped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LiveStatus {
    pub phase: LivePhase,
    pub health: Option<&'static str>,
    /// Stable code of the last problem, for the window to explain.
    pub error_code: Option<&'static str>,
    pub accepted_comments: u64,
    pub duplicate_events: u64,
    /// Not usable right now, for example outside the answer window.
    pub rejected_events: u64,
    /// Failed the platform-neutral checks (empty or oversized comment).
    pub invalid_events: u64,
    pub pages_read: u64,
    /// Quota estimated for this reader: every page read costs one `liveChatMessages.list` call.
    /// A lower bound, because failed calls also cost quota and other apps may share the project.
    pub quota_units_estimate: u64,
    /// Default daily quota of a Google Cloud project, for the window to compare against.
    pub daily_quota_units: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Counter(AtomicU64);

impl Counter {
    pub(crate) fn add(&self, amount: u64) {
        self.0.fetch_add(amount, Ordering::Relaxed);
    }

    fn get(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }

    fn reset(&self) {
        self.0.store(0, Ordering::Relaxed);
    }
}

#[derive(Debug, Default)]
pub(crate) struct Counters {
    pub(crate) accepted: Counter,
    pub(crate) duplicates: Counter,
    pub(crate) rejected: Counter,
    pub(crate) invalid: Counter,
    pub(crate) pages: Counter,
}

#[derive(Debug)]
struct Progress {
    phase: LivePhase,
    health: Option<ConnectorHealth>,
    error_code: Option<&'static str>,
    /// Why the Engine stopped taking events, when the sink gave up.
    sink_problem: Option<&'static str>,
}

#[derive(Debug)]
pub(crate) struct Shared {
    progress: Mutex<Progress>,
    pub(crate) counters: Counters,
    cancel: watch::Sender<u64>,
}

impl Shared {
    fn progress(&self) -> std::sync::MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self) -> Result<(), LiveError> {
        let mut progress = self.progress();
        if matches!(progress.phase, LivePhase::Starting | LivePhase::Running) {
            return Err(LiveError::Busy);
        }
        *progress = Progress {
            phase: LivePhase::Starting,
            health: None,
            error_code: None,
            sink_problem: None,
        };
        let counters = &self.counters;
        for counter in [
            &counters.accepted,
            &counters.duplicates,
            &counters.rejected,
            &counters.invalid,
            &counters.pages,
        ] {
            counter.reset();
        }
        Ok(())
    }

    fn set_phase(&self, phase: LivePhase) {
        self.progress().phase = phase;
    }

    pub(crate) fn set_health(&self, health: ConnectorHealth, error: Option<ConnectorErrorCode>) {
        let mut progress = self.progress();
        progress.health = Some(health);
        progress.error_code = error.map(ConnectorErrorCode::as_str);
    }

    pub(crate) fn set_sink_problem(&self, code: &'static str) {
        self.progress().sink_problem = Some(code);
    }

    fn outcome(progress: &Progress, stop: StopReason) -> (LivePhase, Option<&'static str>) {
        let sink_problem = progress.sink_problem.unwrap_or("session_closed");
        match stop {
            StopReason::LiveEnded => (LivePhase::Ended, None),
            StopReason::Cancelled => (LivePhase::Stopped, None),
            StopReason::Failed(code) => (LivePhase::Failed, Some(code.as_str())),
            StopReason::SinkFailed => (LivePhase::Failed, Some(sink_problem)),
        }
    }

    /// The status the reader will have once it is finished, without leaving `Running` yet. The
    /// end-of-reader reports use it so a new Start (admitted as soon as the phase is terminal)
    /// can never be followed by a stale report from the reader that just ended.
    fn final_status(&self, stop: StopReason) -> LiveStatus {
        let (phase, error_code) = Self::outcome(&self.progress(), stop);
        LiveStatus {
            phase,
            error_code,
            ..self.status()
        }
    }

    fn finish(&self, stop: StopReason) {
        let mut progress = self.progress();
        let (phase, error_code) = Self::outcome(&progress, stop);
        progress.phase = phase;
        progress.error_code = error_code;
    }

    fn status(&self) -> LiveStatus {
        let progress = self.progress();
        let counters = &self.counters;
        LiveStatus {
            phase: progress.phase,
            health: progress.health.map(ConnectorHealth::as_str),
            error_code: progress.error_code,
            accepted_comments: counters.accepted.get(),
            duplicate_events: counters.duplicates.get(),
            rejected_events: counters.rejected.get(),
            invalid_events: counters.invalid.get(),
            pages_read: counters.pages.get(),
            quota_units_estimate: counters.pages.get().saturating_mul(LIST_CALL_QUOTA_UNITS),
            daily_quota_units: DEFAULT_DAILY_QUOTA_UNITS,
        }
    }
}

/// Shared by every command, like `ConnectionGate`: one chat is read at a time.
#[derive(Debug, Clone)]
pub struct YoutubeLive {
    shared: Arc<Shared>,
}

impl Default for YoutubeLive {
    fn default() -> Self {
        Self {
            shared: Arc::new(Shared {
                progress: Mutex::new(Progress {
                    phase: LivePhase::Idle,
                    health: None,
                    error_code: None,
                    sink_problem: None,
                }),
                counters: Counters::default(),
                cancel: watch::channel(0).0,
            }),
        }
    }
}

impl YoutubeLive {
    pub fn status(&self) -> LiveStatus {
        self.shared.status()
    }

    /// Asks the chat loop to stop. Does nothing when no chat is being read.
    pub fn stop(&self) {
        if matches!(
            self.shared.progress().phase,
            LivePhase::Starting | LivePhase::Running
        ) {
            self.shared
                .cancel
                .send_modify(|count| *count = count.wrapping_add(1));
        }
    }

    /// Stops the chat loop and waits (up to `limit`) for it to end, so a caller that is about to
    /// revoke the credentials knows the loop is no longer using them.
    pub async fn stop_and_wait(&self, limit: Duration) {
        self.stop();
        let deadline = tokio::time::Instant::now() + limit;
        while tokio::time::Instant::now() < deadline
            && matches!(
                self.shared.progress().phase,
                LivePhase::Starting | LivePhase::Running
            )
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Starts (or rejoins) the game session for the selected pack, then reads `chat` on a task.
    /// An open session is reused, so a restart of the reader keeps the scores.
    ///
    /// `on_finish` runs once when the loop ends for any reason, including a panic, with the final
    /// status. It does not run when `start` itself fails.
    pub async fn start<T>(
        &self,
        parts: LiveParts,
        chat: LiveChat,
        transport: T,
        on_finish: impl FnOnce(&LiveStatus) + Send + 'static,
    ) -> Result<LiveStatus, LiveError>
    where
        T: ChatTransport + 'static,
    {
        self.shared.begin()?;
        // Subscribed before any await, so a Stop pressed while the session starts is not lost.
        let cancel = self.shared.cancel.subscribe();
        match self
            .launch(parts, &chat, transport, cancel, on_finish)
            .await
        {
            Ok(()) => Ok(self.status()),
            Err(error) => {
                self.shared.set_phase(LivePhase::Idle);
                Err(error)
            }
        }
    }

    async fn launch<T>(
        &self,
        parts: LiveParts,
        chat: &LiveChat,
        transport: T,
        mut cancel: watch::Receiver<u64>,
        on_finish: impl FnOnce(&LiveStatus) + Send + 'static,
    ) -> Result<(), LiveError>
    where
        T: ChatTransport + 'static,
    {
        let live = LiveReference::new(chat.live_chat_id()).map_err(|_| LiveError::InvalidChat)?;
        let room = chat.live_chat_id().to_owned();
        let (pack_id, version) = selected_pack(&parts.database_path).await?;
        match parts
            .control
            .start(new_command_id()?, pack_id, version)
            .await
        {
            Ok(()) | Err(NativeSessionError::Rejected("session_already_active")) => {}
            Err(error) => return Err(LiveError::Command(error)),
        }
        let shared = Arc::clone(&self.shared);
        let state = parts.state.clone();
        shared.set_phase(LivePhase::Running);
        let reading = tokio::spawn({
            let shared = Arc::clone(&shared);
            async move {
                let mut connector = YouTubeConnector::new(transport);
                let mut sink =
                    EngineSink::new(parts.ingress, parts.state, Arc::clone(&shared), room);
                let mut env = TokioEnv;
                tokio::select! {
                    stop = run_live_chat(
                        &mut connector,
                        &live,
                        None,
                        BackoffPolicy::default(),
                        &mut env,
                        &mut sink,
                    ) => stop,
                    _ = cancel.changed() => StopReason::Cancelled,
                }
            }
        });
        // A panic in the loop still ends in a terminal phase, never a reader stuck on Running.
        tokio::spawn(async move {
            let stop = reading
                .await
                .unwrap_or(StopReason::Failed(ConnectorErrorCode::Internal));
            // Report first, leave `Running` last: a Start is admitted the moment the phase is
            // terminal, and must not be overwritten by this reader's late reports.
            let status = shared.final_status(stop);
            // However the reader ended, the source is no longer connected.
            state.set_connector(
                live_quiz_domain::Platform::Youtube,
                ConnectorHealth::Disconnected,
                status.error_code,
            );
            on_finish(&status);
            shared.finish(stop);
        });
        Ok(())
    }
}

async fn selected_pack(path: &std::path::Path) -> Result<(GamePackId, PackVersion), LiveError> {
    let path = path.to_owned();
    let pack = tokio::task::spawn_blocking(move || LocalDatabase::open(path)?.selected_pack())
        .await
        .map_err(|_| LiveError::Worker)?
        .map_err(LiveError::Storage)?
        .ok_or(LiveError::NoPack)?;
    let id = GamePackId::new(pack.game_pack_id).map_err(|_| LiveError::NoPack)?;
    let version = PackVersion::new(pack.version).map_err(|_| LiveError::NoPack)?;
    Ok((id, version))
}

fn new_command_id() -> Result<CommandId, LiveError> {
    let mut bytes = [0; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| LiveError::CommandId)?;
    CommandId::new(format!("studio-youtube-{}", URL_SAFE_NO_PAD.encode(bytes)))
        .map_err(|_| LiveError::CommandId)
}

/// Real waiting and a random jitter source. Cancelling is done by the task around the loop.
struct TokioEnv;

impl RunnerEnv for TokioEnv {
    async fn wait(&mut self, delay_ms: u64) -> bool {
        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        true
    }

    fn jitter_sample(&mut self) -> u64 {
        let mut bytes = [0; 8];
        if SystemRandom::new().fill(&mut bytes).is_err() {
            return 0;
        }
        u64::from_le_bytes(bytes)
    }
}

impl crate::StudioRuntime {
    /// What the YouTube chat loop needs. `None` in the Simulator profile, which never reads a
    /// real platform.
    pub fn youtube_live_parts(&self) -> Option<LiveParts> {
        self.youtube_live.clone()
    }

    /// Marks one platform's connector as ready (for YouTube: a channel is connected and a
    /// broadcast picked), or not. The preflight's connector check passes while at least one
    /// platform is ready, so a platform still connecting does not block the others. A new session
    /// can only start while every blocking preflight check passes.
    pub fn set_platform_ready(&mut self, platform: live_quiz_domain::Platform, is_ready: bool) {
        self.platforms = self.platforms.with(platform, is_ready);
        let mut report = self.preflight;
        report.connector = if self.platforms.any_ready() {
            crate::preflight::CheckStatus::Passed
        } else {
            crate::preflight::CheckStatus::Blocker
        };
        self.update_preflight(report);
    }

    /// Ready state of each platform Studio can read live chat from.
    pub fn platform_readiness(&self) -> &crate::platform_readiness::PlatformReadiness {
        &self.platforms
    }
}
