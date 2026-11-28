//! Native session controls for the isolated Simulator profile.

use crate::StudioRuntime;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use live_quiz_domain::{AnswerText, RoundId, RoundState, SessionId};
use live_quiz_game_engine::{CommandId, GamePackId, PackVersion, SessionStore};
use live_quiz_local_api::commands::{NativeSessionControl, NativeSessionError};
use live_quiz_persistence_sqlite::{LocalDatabase, PersistenceError, pack_selection::PackSummary};
use ring::rand::{SecureRandom, SystemRandom};
use serde::Serialize;
use std::{fmt, path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

const ROUND_POLL_INTERVAL: Duration = Duration::from_millis(50);
const ROUND_STEP_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Serialize)]
pub struct SimulatorSessionStatus {
    pub selected_pack_title: Option<String>,
    pub session_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SimulatorRoundResult {
    pub accepted_comments: u32,
    pub correct_viewers: u32,
    pub ignored_duplicate: bool,
}

#[derive(Debug)]
pub enum SimulatorSessionError {
    NoPack,
    SessionChanged,
    InvalidAnswer,
    NoRemainingQuestions,
    RoundTimeout,
    RoundRunning,
    CommandId,
    Command(NativeSessionError),
    Storage(PersistenceError),
    Worker(tokio::task::JoinError),
}

impl SimulatorSessionError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoPack | Self::Command(NativeSessionError::Rejected("game_pack_unavailable")) => {
                "simulator_pack_unavailable"
            }
            Self::SessionChanged => "simulator_session_changed",
            Self::InvalidAnswer => "simulator_invalid_answer",
            Self::NoRemainingQuestions => "simulator_no_remaining_questions",
            Self::RoundTimeout => "simulator_round_timeout",
            Self::RoundRunning => "simulator_round_running",
            Self::Command(NativeSessionError::Rejected("outside_answer_window")) => {
                "simulator_answer_window_closed"
            }
            Self::Command(NativeSessionError::Rejected("stale_round")) => "simulator_round_changed",
            Self::Command(NativeSessionError::Rejected(
                "invalid_transition" | "recovery_required",
            )) => "simulator_round_unavailable",
            Self::Command(NativeSessionError::PreflightBlocked) => "simulator_preflight_blocked",
            Self::Storage(_) | Self::Worker(_) => "simulator_storage_error",
            Self::CommandId | Self::Command(_) => "simulator_command_failed",
        }
    }
}

impl fmt::Display for SimulatorSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Command(error) => error.fmt(f),
            Self::Storage(error) => write!(f, "read Simulator profile: {error}"),
            Self::Worker(error) => write!(f, "Simulator profile worker failed: {error}"),
            _ => f.write_str(self.code()),
        }
    }
}

impl std::error::Error for SimulatorSessionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Command(error) => Some(error),
            Self::Storage(error) => Some(error),
            Self::Worker(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct SimulatorSessions {
    control: NativeSessionControl,
    database_path: PathBuf,
    round_slot: Arc<Semaphore>,
}

impl StudioRuntime {
    pub fn simulator_sessions(&self) -> Option<SimulatorSessions> {
        Some(SimulatorSessions {
            control: self.simulator_control.clone()?,
            database_path: self.database_path.clone(),
            round_slot: self.simulator_round_slot.clone(),
        })
    }
}

impl SimulatorSessions {
    pub async fn status(&self) -> Result<SimulatorSessionStatus, SimulatorSessionError> {
        Ok(self.read_context().await?.status())
    }

    pub async fn start(&self) -> Result<SimulatorSessionStatus, SimulatorSessionError> {
        let context = self.read_context().await?;
        if context.open_session.is_some() {
            return Ok(context.status());
        }
        let pack = context.selected_pack.ok_or(SimulatorSessionError::NoPack)?;
        let pack_id =
            GamePackId::new(pack.game_pack_id).map_err(|_| SimulatorSessionError::NoPack)?;
        let version = PackVersion::new(pack.version).map_err(|_| SimulatorSessionError::NoPack)?;
        match self
            .control
            .start(new_command_id()?, pack_id, version)
            .await
        {
            Ok(()) | Err(NativeSessionError::Rejected("session_already_active")) => {
                self.status().await
            }
            Err(error) => Err(SimulatorSessionError::Command(error)),
        }
    }

    pub async fn abort(
        &self,
        expected_session: &str,
    ) -> Result<SimulatorSessionStatus, SimulatorSessionError> {
        let expected =
            SessionId::new(expected_session).map_err(|_| SimulatorSessionError::SessionChanged)?;
        let context = self.read_context().await?;
        match &context.open_session {
            None => return Ok(context.status()),
            Some(open) if open != &expected => return Err(SimulatorSessionError::SessionChanged),
            Some(_) => (),
        }
        match self.control.abort(new_command_id()?, expected).await {
            Ok(()) => self.status().await,
            Err(
                error @ NativeSessionError::Rejected("session_not_found" | "invalid_transition"),
            ) => {
                let current = self.status().await?;
                match current.session_id.as_deref() {
                    None => Ok(current),
                    Some(open) if open != expected_session => {
                        Err(SimulatorSessionError::SessionChanged)
                    }
                    Some(_) => Err(SimulatorSessionError::Command(error)),
                }
            }
            Err(error) => Err(SimulatorSessionError::Command(error)),
        }
    }

    pub async fn run_round(
        &self,
        expected_session: &str,
        answer: String,
    ) -> Result<SimulatorRoundResult, SimulatorSessionError> {
        let _permit = self
            .round_slot
            .try_acquire()
            .map_err(|_| SimulatorSessionError::RoundRunning)?;
        let session =
            SessionId::new(expected_session).map_err(|_| SimulatorSessionError::SessionChanged)?;
        if answer.trim().is_empty() {
            return Err(SimulatorSessionError::InvalidAnswer);
        }
        let answer = AnswerText::new(answer).map_err(|_| SimulatorSessionError::InvalidAnswer)?;
        let prepare = new_command_id()?;
        let start = new_command_id()?;
        let close = new_command_id()?;
        let round = RoundId::new(prepare.as_str()).map_err(|_| SimulatorSessionError::CommandId)?;
        if self.read_context().await?.open_session.as_ref() != Some(&session) {
            return Err(SimulatorSessionError::SessionChanged);
        }
        match self.control.prepare_round(prepare, session.clone()).await {
            Ok(()) => {}
            Err(NativeSessionError::Rejected("no_remaining_questions")) => {
                return Err(SimulatorSessionError::NoRemainingQuestions);
            }
            Err(NativeSessionError::Rejected("session_not_found")) => {
                return Err(SimulatorSessionError::SessionChanged);
            }
            Err(error) => return Err(error.into()),
        }
        self.control
            .start_round(start, session.clone(), round.clone())
            .await?;

        tokio::time::timeout(ROUND_STEP_TIMEOUT, async {
            loop {
                let view = self.control.round(session.clone(), round.clone()).await?;
                match view.round_state {
                    RoundState::AcceptingAnswers => return Ok(()),
                    RoundState::Countdown => tokio::time::sleep(ROUND_POLL_INTERVAL).await,
                    _ => return Err(NativeSessionError::Rejected("outside_answer_window")),
                }
            }
        })
        .await
        .map_err(|_| SimulatorSessionError::RoundTimeout)??;

        self.control
            .submit_simulator_answer(session.clone(), round.clone(), &answer)
            .await?;
        let ignored_duplicate = !self
            .control
            .submit_simulator_answer(session.clone(), round.clone(), &answer)
            .await?;
        match self
            .control
            .close_round(close, session.clone(), round.clone())
            .await
        {
            Ok(()) | Err(NativeSessionError::Rejected("invalid_transition")) => {
                // The Engine may have closed the window using its own deadline.
            }
            Err(error) => return Err(error.into()),
        }

        tokio::time::timeout(ROUND_STEP_TIMEOUT, async {
            loop {
                let view = self.control.round(session.clone(), round.clone()).await?;
                if let Some(result) = view.result {
                    let counts = result.counts();
                    return Ok(SimulatorRoundResult {
                        accepted_comments: counts.accepted_comment_count.get(),
                        correct_viewers: counts.correct_users_count.get(),
                        ignored_duplicate,
                    });
                }
                tokio::time::sleep(ROUND_POLL_INTERVAL).await;
            }
        })
        .await
        .map_err(|_| SimulatorSessionError::RoundTimeout)?
    }

    async fn read_context(&self) -> Result<SessionContext, SimulatorSessionError> {
        let path = self.database_path.clone();
        tokio::task::spawn_blocking(move || {
            let mut database = LocalDatabase::open(path)?;
            Ok(SessionContext {
                open_session: database
                    .load_open_session()?
                    .map(|session| session.session_id().clone()),
                selected_pack: database.selected_pack()?,
            })
        })
        .await
        .map_err(SimulatorSessionError::Worker)?
        .map_err(SimulatorSessionError::Storage)
    }
}

impl From<NativeSessionError> for SimulatorSessionError {
    fn from(error: NativeSessionError) -> Self {
        Self::Command(error)
    }
}

struct SessionContext {
    open_session: Option<SessionId>,
    selected_pack: Option<PackSummary>,
}

impl SessionContext {
    fn status(self) -> SimulatorSessionStatus {
        SimulatorSessionStatus {
            selected_pack_title: self.selected_pack.map(|pack| pack.title),
            session_id: self.open_session.map(|id| id.as_str().to_owned()),
        }
    }
}

fn new_command_id() -> Result<CommandId, SimulatorSessionError> {
    let mut bytes = [0; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| SimulatorSessionError::CommandId)?;
    CommandId::new(format!("studio-sim-{}", URL_SAFE_NO_PAD.encode(bytes)))
        .map_err(|_| SimulatorSessionError::CommandId)
}
