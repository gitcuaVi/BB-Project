//! Persistence ports (02.02). Adapters store decisions already made by the Engine/Domain.

use crate::leaderboard::LeaderboardError;
use crate::leaderboard::LeaderboardSnapshot;
use crate::{Leaderboard, RoundId, RoundResult, SessionId, ValidationError};
use serde::{Deserialize, Serialize};

/// Immutable receipt input. A full leaderboard preserves participants and stable join order;
/// SQL projections alone are insufficient for recovery. This is an internal storage format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SettlementRecord")]
pub struct RoundSettlement {
    session_id: SessionId,
    round_id: RoundId,
    result: RoundResult,
    leaderboard: LeaderboardSnapshot,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettlementRecord {
    session_id: SessionId,
    round_id: RoundId,
    result: RoundResult,
    leaderboard: LeaderboardSnapshot,
}

impl TryFrom<SettlementRecord> for RoundSettlement {
    type Error = LeaderboardError;

    fn try_from(record: SettlementRecord) -> Result<Self, Self::Error> {
        let leaderboard = Leaderboard::restore(record.leaderboard)?;
        Self::new(
            record.session_id,
            record.round_id,
            record.result,
            &leaderboard,
        )
        .map_err(LeaderboardError::InvalidSnapshot)
    }
}

impl RoundSettlement {
    pub fn new(
        session_id: SessionId,
        round_id: RoundId,
        result: RoundResult,
        leaderboard: &Leaderboard,
    ) -> Result<Self, ValidationError> {
        if !leaderboard.has_applied(&round_id) {
            return Err(ValidationError::Inconsistent {
                rule: "settlement requires leaderboard with the round applied",
            });
        }
        Ok(Self {
            session_id,
            round_id,
            result,
            leaderboard: leaderboard.snapshot(),
        })
    }

    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }

    pub fn round_id(&self) -> &RoundId {
        &self.round_id
    }

    pub fn result(&self) -> &RoundResult {
        &self.result
    }

    pub fn leaderboard(&self) -> &LeaderboardSnapshot {
        &self.leaderboard
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettlementCommit {
    Committed,
    AlreadyCommitted,
}

/// Implementations must atomically store result, leaderboard and event receipt.
/// Exact retries are no-ops; reusing a round with different content is a conflict.
/// `Error` is adapter-owned and must retain I/O context without exposing SQL types here.
pub trait RoundResultRepository {
    type Error: std::error::Error;

    fn commit_round(
        &mut self,
        settlement: &RoundSettlement,
    ) -> Result<SettlementCommit, Self::Error>;

    fn round_result(
        &self,
        session_id: &SessionId,
        round_id: &RoundId,
    ) -> Result<Option<RoundResult>, Self::Error>;
}
