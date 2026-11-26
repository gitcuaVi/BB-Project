use crate::{PinnedGamePack, SessionError, SessionState, SessionTime};
use live_quiz_domain::leaderboard::LeaderboardSnapshot;
use live_quiz_domain::recovery::EventSequence;
use live_quiz_domain::{Leaderboard, RoundState, SessionId};
use serde::{Deserialize, Serialize};

pub const MAX_SESSION_PARTICIPANTS: usize = 10_000;

/// Read-only session metadata and current standings, without creating a recovery snapshot.
#[derive(Debug)]
pub struct SessionView<'a> {
    pub session_id: &'a SessionId,
    pub revision: EventSequence,
    pub round_sequence: EventSequence,
    pub state: SessionState,
    pub game_pack: &'a PinnedGamePack,
    pub leaderboard: &'a Leaderboard,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SnapshotRecord")]
pub struct SessionSnapshot {
    #[serde(default = "zero_sequence", skip_serializing_if = "is_zero")]
    pub(crate) round_sequence: EventSequence,
    #[serde(default = "idle", skip_serializing_if = "is_idle")]
    pub(crate) round_state: RoundState,
    pub(crate) session_id: SessionId,
    pub(crate) revision: EventSequence,
    pub(crate) session_state: SessionState,
    pub(crate) game_pack: PinnedGamePack,
    pub(crate) started_at: SessionTime,
    pub(crate) ended_at: Option<SessionTime>,
    pub(crate) leaderboard: LeaderboardSnapshot,
}
impl SessionSnapshot {
    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }
    pub fn revision(&self) -> EventSequence {
        self.revision
    }
    pub fn state(&self) -> SessionState {
        self.session_state
    }
    pub fn game_pack(&self) -> &PinnedGamePack {
        &self.game_pack
    }
    pub fn started_at(&self) -> SessionTime {
        self.started_at
    }
    pub fn ended_at(&self) -> Option<SessionTime> {
        self.ended_at
    }
    pub fn leaderboard(&self) -> &LeaderboardSnapshot {
        &self.leaderboard
    }
    pub fn round_state(&self) -> RoundState {
        self.round_state
    }
    pub fn round_sequence(&self) -> EventSequence {
        self.round_sequence
    }
    /// Adapter merges a validated round checkpoint newer than the lifecycle checkpoint.
    pub fn with_round_checkpoint(
        mut self,
        round: &crate::rounds::RoundCheckpoint,
    ) -> Result<Self, crate::rounds::RoundError> {
        round.validate()?;
        if round.session_id() != self.session_id()
            || round.package_id() != self.game_pack().package_id()
            || round.sequence() < self.round_sequence
        {
            return Err(crate::rounds::RoundError::InvalidCheckpoint);
        }
        if round.sequence() > self.round_sequence {
            self.round_sequence = round.sequence();
            self.leaderboard = round.leaderboard().clone();
            self.round_state = round.state();
        }
        Ok(self)
    }
    pub fn validate(&self) -> Result<(), SessionError> {
        let board = Leaderboard::restore(self.leaderboard.clone())?;
        let snapshot = board.snapshot();
        if self.revision == EventSequence::ZERO
            || self.session_state.is_terminal() != self.ended_at.is_some()
            || snapshot.participants.len() > MAX_SESSION_PARTICIPANTS
            || snapshot.next_join_order != snapshot.participants.len() as u64
            || (self.session_state.is_terminal() && self.round_state != RoundState::Idle)
            || (self.round_sequence == EventSequence::ZERO
                && (!snapshot.applied_round_ids.is_empty() || self.round_state != RoundState::Idle))
            || (self.round_sequence == EventSequence::ZERO
                && snapshot.participants.iter().any(|p| {
                    p.total_score.get() != 0
                        || p.correct_answers_count.get() != 0
                        || p.total_correct_response_time_ms.get() != 0
                }))
        {
            return Err(SessionError::InvalidSnapshot);
        }
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotRecord {
    #[serde(default = "zero_sequence")]
    round_sequence: EventSequence,
    #[serde(default = "idle")]
    round_state: RoundState,
    session_id: SessionId,
    revision: EventSequence,
    session_state: SessionState,
    game_pack: PinnedGamePack,
    started_at: SessionTime,
    ended_at: Option<SessionTime>,
    leaderboard: LeaderboardSnapshot,
}
impl TryFrom<SnapshotRecord> for SessionSnapshot {
    type Error = SessionError;
    fn try_from(value: SnapshotRecord) -> Result<Self, Self::Error> {
        let mut snapshot = Self {
            round_sequence: value.round_sequence,
            round_state: value.round_state,
            session_id: value.session_id,
            revision: value.revision,
            session_state: value.session_state,
            game_pack: value.game_pack,
            started_at: value.started_at,
            ended_at: value.ended_at,
            leaderboard: value.leaderboard,
        };
        snapshot.validate()?;
        snapshot.leaderboard = Leaderboard::restore(snapshot.leaderboard)?.snapshot();
        Ok(snapshot)
    }
}
fn zero_sequence() -> EventSequence {
    EventSequence::ZERO
}
fn is_zero(v: &EventSequence) -> bool {
    *v == EventSequence::ZERO
}
fn idle() -> RoundState {
    RoundState::Idle
}
fn is_idle(v: &RoundState) -> bool {
    *v == RoundState::Idle
}
