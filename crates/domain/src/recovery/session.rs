use super::EventSequence;
use crate::leaderboard::{LeaderboardError, LeaderboardSnapshot};
use crate::repository::RoundSettlement;
use crate::{Leaderboard, RoundId, RoundResult, SessionId, ValidationError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Projection of durable, settled rounds; contains no live state or monotonic instant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SessionRecord")]
pub struct SettledSession {
    session_id: SessionId,
    last_event_sequence: EventSequence,
    results: BTreeMap<RoundId, RoundResult>,
    leaderboard: LeaderboardSnapshot,
}

impl SettledSession {
    pub fn new(session_id: SessionId) -> Self {
        Self {
            session_id,
            last_event_sequence: EventSequence::ZERO,
            results: BTreeMap::new(),
            leaderboard: Leaderboard::new().snapshot(),
        }
    }

    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }
    pub fn last_event_sequence(&self) -> EventSequence {
        self.last_event_sequence
    }
    pub fn results(&self) -> &BTreeMap<RoundId, RoundResult> {
        &self.results
    }
    pub fn leaderboard(&self) -> &LeaderboardSnapshot {
        &self.leaderboard
    }

    /// Atomic ordered replay: duplicate, missing and foreign events are errors, never skipped.
    /// Repeating recovery starts from a fresh projection/snapshot, rather than reapplying events.
    pub fn replay(
        &mut self,
        sequence: EventSequence,
        settlement: &RoundSettlement,
    ) -> Result<(), ValidationError> {
        let invalid = |rule| ValidationError::Inconsistent { rule };
        if settlement.session_id() != &self.session_id {
            return Err(invalid("replay event belongs to a different session"));
        }
        if sequence != self.last_event_sequence.next()? {
            return Err(invalid("replay requires the next contiguous sequence"));
        }
        if self.results.contains_key(settlement.round_id()) {
            return Err(invalid("replay round is already settled"));
        }
        let mut expected: BTreeSet<&RoundId> = self.results.keys().collect();
        expected.insert(settlement.round_id());
        let supplied: BTreeSet<&RoundId> =
            settlement.leaderboard().applied_round_ids.iter().collect();
        if expected != supplied {
            return Err(invalid(
                "replay leaderboard must contain exactly the settled rounds",
            ));
        }
        self.results
            .insert(settlement.round_id().clone(), settlement.result().clone());
        self.leaderboard = settlement.leaderboard().clone();
        self.last_event_sequence = sequence;
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionRecord {
    session_id: SessionId,
    last_event_sequence: EventSequence,
    results: BTreeMap<RoundId, RoundResult>,
    leaderboard: LeaderboardSnapshot,
}

impl TryFrom<SessionRecord> for SettledSession {
    type Error = LeaderboardError;

    fn try_from(record: SessionRecord) -> Result<Self, Self::Error> {
        let leaderboard = Leaderboard::restore(record.leaderboard)?.snapshot();
        let expected: BTreeSet<&RoundId> = record.results.keys().collect();
        let supplied: BTreeSet<&RoundId> = leaderboard.applied_round_ids.iter().collect();
        if expected != supplied || record.last_event_sequence.get() != record.results.len() as u64 {
            return Err(LeaderboardError::InvalidSnapshot(
                ValidationError::Inconsistent {
                    rule: "settled snapshot requires one event per result and matching applied rounds",
                },
            ));
        }
        Ok(Self {
            session_id: record.session_id,
            last_event_sequence: record.last_event_sequence,
            results: record.results,
            leaderboard,
        })
    }
}
