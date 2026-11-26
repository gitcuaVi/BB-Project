//! Snapshot/restore của leaderboard cho recovery (03.05). Định dạng nội bộ của runtime local,
//! không phải contract trao đổi; có `snapshot_version` để migrate về sau.

use super::board::{JoinOrder, Leaderboard, LeaderboardError, ParticipantRecord};
use super::entry::{ParticipantStanding, Rank, TotalResponseTimeMs};
use crate::error::ValidationError;
use crate::ids::{RoundId, UserId};
use crate::participant::{Participant, ParticipantKey, Platform};
use crate::score::{Count, Score};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

pub const LEADERBOARD_SNAPSHOT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeaderboardSnapshot {
    pub snapshot_version: u32,
    pub next_join_order: JoinOrder,
    /// Sắp theo `join_order` để cùng state luôn ra cùng byte.
    pub participants: Vec<ParticipantSnapshot>,
    /// Sắp tăng dần.
    pub applied_round_ids: Vec<RoundId>,
    /// Sắp theo hạng.
    pub previous_ranks: Vec<PreviousRankSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticipantSnapshot {
    pub participant: Participant,
    pub join_order: JoinOrder,
    pub total_score: Score,
    pub correct_answers_count: Count,
    pub total_correct_response_time_ms: TotalResponseTimeMs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviousRankSnapshot {
    pub platform: Platform,
    pub platform_user_id: UserId,
    pub rank: Rank,
}

impl LeaderboardSnapshot {
    /// Index the validated snapshot for participant comparisons during replay and persistence.
    pub fn participants_by_key(&self) -> HashMap<ParticipantKey, &ParticipantSnapshot> {
        self.participants
            .iter()
            .map(|entry| (entry.participant.key(), entry))
            .collect()
    }
}

impl Leaderboard {
    pub fn snapshot(&self) -> LeaderboardSnapshot {
        let mut participants: Vec<ParticipantSnapshot> = self
            .records
            .values()
            .map(|record| ParticipantSnapshot {
                participant: record.participant.clone(),
                join_order: record.join_order,
                total_score: record.standing.total_score,
                correct_answers_count: record.standing.correct_answers_count,
                total_correct_response_time_ms: record.standing.total_correct_response_time_ms,
            })
            .collect();
        participants.sort_by_key(|participant| participant.join_order);

        let mut previous_ranks: Vec<PreviousRankSnapshot> = self
            .previous_ranks
            .iter()
            .map(|(key, rank)| PreviousRankSnapshot {
                platform: key.platform,
                platform_user_id: key.user_id.clone(),
                rank: *rank,
            })
            .collect();
        previous_ranks.sort_by_key(|previous| previous.rank);

        LeaderboardSnapshot {
            snapshot_version: LEADERBOARD_SNAPSHOT_VERSION,
            next_join_order: self.next_join_order,
            participants,
            applied_round_ids: self.applied_rounds.iter().cloned().collect(),
            previous_ranks,
        }
    }

    /// Dựng lại từ snapshot, từ chối snapshot không nhất quán thay vì đoán.
    pub fn restore(snapshot: LeaderboardSnapshot) -> Result<Self, LeaderboardError> {
        let invalid =
            |rule| LeaderboardError::InvalidSnapshot(ValidationError::Inconsistent { rule });
        if snapshot.snapshot_version != LEADERBOARD_SNAPSHOT_VERSION {
            return Err(invalid("unsupported leaderboard snapshot_version"));
        }
        let mut records = HashMap::with_capacity(snapshot.participants.len());
        let mut join_orders = HashSet::with_capacity(snapshot.participants.len());
        for item in snapshot.participants {
            let standing = ParticipantStanding {
                total_score: item.total_score,
                correct_answers_count: item.correct_answers_count,
                total_correct_response_time_ms: item.total_correct_response_time_ms,
            }
            .validate()
            .map_err(LeaderboardError::InvalidSnapshot)?;
            if item.join_order >= snapshot.next_join_order || !join_orders.insert(item.join_order) {
                return Err(invalid(
                    "join_order must be unique and below next_join_order",
                ));
            }
            let key = item.participant.key();
            let record = ParticipantRecord {
                participant: item.participant,
                join_order: item.join_order,
                standing,
            };
            if records.insert(key, record).is_some() {
                return Err(invalid("participant appears twice"));
            }
        }
        let applied_rounds: BTreeSet<RoundId> =
            snapshot.applied_round_ids.iter().cloned().collect();
        if applied_rounds.len() != snapshot.applied_round_ids.len() {
            return Err(invalid("applied_round_ids must be unique"));
        }
        let mut previous_ranks = HashMap::with_capacity(snapshot.previous_ranks.len());
        for previous in snapshot.previous_ranks {
            let key = ParticipantKey {
                platform: previous.platform,
                user_id: previous.platform_user_id,
            };
            if !records.contains_key(&key) || previous_ranks.insert(key, previous.rank).is_some() {
                return Err(invalid(
                    "previous rank must reference a unique known participant",
                ));
            }
        }
        Ok(Self {
            records,
            next_join_order: snapshot.next_join_order,
            applied_rounds,
            previous_ranks,
        })
    }
}
