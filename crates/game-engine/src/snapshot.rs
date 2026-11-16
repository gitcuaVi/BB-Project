use crate::{PinnedGamePack, SessionError, SessionState, SessionTime};
use live_quiz_domain::leaderboard::LeaderboardSnapshot;
use live_quiz_domain::recovery::EventSequence;
use live_quiz_domain::{Leaderboard, RoundState, SessionId};
use serde::{Deserialize, Serialize};

pub const MAX_SESSION_PARTICIPANTS: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SnapshotRecord")]
pub struct SessionSnapshot {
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
        RoundState::Idle
    }
    pub fn validate(&self) -> Result<(), SessionError> {
        let board = Leaderboard::restore(self.leaderboard.clone())?;
        let snapshot = board.snapshot();
        if self.revision == EventSequence::ZERO
            || self.session_state.is_terminal() != self.ended_at.is_some()
            || snapshot.participants.len() > MAX_SESSION_PARTICIPANTS
            || snapshot.next_join_order != snapshot.participants.len() as u64
            || !snapshot.applied_round_ids.is_empty()
            || !snapshot.previous_ranks.is_empty()
            || snapshot.participants.iter().any(|participant| {
                participant.total_score.get() != 0
                    || participant.correct_answers_count.get() != 0
                    || participant.total_correct_response_time_ms.get() != 0
            })
        {
            return Err(SessionError::InvalidSnapshot);
        }
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotRecord {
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
