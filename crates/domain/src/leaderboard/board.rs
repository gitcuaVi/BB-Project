use super::entry::{LeaderboardEntry, ParticipantStanding, Rank};
use super::view::{LeaderboardView, MAX_LEADERBOARD_ENTRIES};
use crate::error::ValidationError;
use crate::ids::RoundId;
use crate::participant::{Participant, ParticipantKey};
use crate::score::Count;
use crate::scoring::ScoreAward;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

/// Thứ tự tham gia phiên (0 = người đầu tiên). Dùng thay cho monotonic timestamp để tie-break vẫn
/// đúng sau restart, vì monotonic instant không được serialize.
pub type JoinOrder = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ParticipantRecord {
    pub(super) participant: Participant,
    pub(super) join_order: JoinOrder,
    pub(super) standing: ParticipantStanding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeaderboardError {
    /// Một vòng có hai award cho cùng người: vi phạm first-answer policy ở bước chấm.
    DuplicateAwardInRound {
        round_id: RoundId,
        participant: ParticipantKey,
    },
    /// Tổng điểm/số câu/thời gian vượt giới hạn contract.
    StandingOverflow {
        participant: ParticipantKey,
    },
    InvalidSnapshot(ValidationError),
}

impl fmt::Display for LeaderboardError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateAwardInRound {
                round_id,
                participant,
            } => {
                write!(
                    formatter,
                    "round {round_id} awards {} twice",
                    participant.user_id
                )
            }
            Self::StandingOverflow { participant } => {
                write!(
                    formatter,
                    "standing of {} exceeds contract limits",
                    participant.user_id
                )
            }
            Self::InvalidSnapshot(error) => {
                write!(formatter, "invalid leaderboard snapshot: {error}")
            }
        }
    }
}

impl std::error::Error for LeaderboardError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidSnapshot(error) => Some(error),
            Self::DuplicateAwardInRound { .. } | Self::StandingOverflow { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundApplication {
    Applied,
    /// `round_id` đã được cộng trước đó; không thay đổi gì (replay/retry an toàn).
    AlreadyApplied,
}

/// Bảng xếp hạng của một phiên. Chỉ Game Engine mutate; mọi thao tác deterministic.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leaderboard {
    pub(super) records: HashMap<ParticipantKey, ParticipantRecord>,
    pub(super) next_join_order: JoinOrder,
    pub(super) applied_rounds: BTreeSet<RoundId>,
    pub(super) previous_ranks: HashMap<ParticipantKey, Rank>,
}

impl Leaderboard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ghi nhận người chơi có comment trong phiên, theo thứ tự Engine nhận event.
    /// Lần đầu cấp `JoinOrder`; các lần sau chỉ cập nhật tên/avatar hiển thị mới nhất.
    pub fn record_participation(&mut self, participant: &Participant) -> JoinOrder {
        let key = participant.key();
        if let Some(record) = self.records.get_mut(&key) {
            record.participant = participant.clone();
            return record.join_order;
        }
        let join_order = self.next_join_order;
        self.next_join_order += 1;
        self.records.insert(
            key,
            ParticipantRecord {
                participant: participant.clone(),
                join_order,
                standing: ParticipantStanding::EMPTY,
            },
        );
        join_order
    }

    /// Cộng điểm một vòng (award theo thứ tự nhanh nhất trước). Atomic: lỗi thì không đổi gì.
    /// Idempotent theo `round_id`.
    pub fn apply_round(
        &mut self,
        round_id: &RoundId,
        awards: &[ScoreAward],
    ) -> Result<RoundApplication, LeaderboardError> {
        if self.applied_rounds.contains(round_id) {
            return Ok(RoundApplication::AlreadyApplied);
        }
        let updated = self.updated_standings(round_id, awards)?;
        let ranks_before = self.rank_map();
        for award in awards {
            self.record_participation(&award.participant);
        }
        for (key, standing) in updated {
            if let Some(record) = self.records.get_mut(&key) {
                record.standing = standing;
            }
        }
        self.previous_ranks = ranks_before;
        self.applied_rounds.insert(round_id.clone());
        Ok(RoundApplication::Applied)
    }

    fn updated_standings(
        &self,
        round_id: &RoundId,
        awards: &[ScoreAward],
    ) -> Result<Vec<(ParticipantKey, ParticipantStanding)>, LeaderboardError> {
        let mut seen = HashSet::new();
        let mut updated = Vec::with_capacity(awards.len());
        for award in awards {
            let key = award.participant.key();
            if !seen.insert(key.clone()) {
                return Err(LeaderboardError::DuplicateAwardInRound {
                    round_id: round_id.clone(),
                    participant: key,
                });
            }
            let current = self
                .records
                .get(&key)
                .map_or(ParticipantStanding::EMPTY, |record| record.standing);
            let next = current
                .with_correct_answer(award.round_score, award.response_time)
                .ok_or_else(|| LeaderboardError::StandingOverflow {
                    participant: key.clone(),
                })?;
            updated.push((key, next));
        }
        Ok(updated)
    }

    pub fn has_applied(&self, round_id: &RoundId) -> bool {
        self.applied_rounds.contains(round_id)
    }

    pub fn applied_rounds_count(&self) -> usize {
        self.applied_rounds.len()
    }

    pub fn participants_count(&self) -> usize {
        self.records.len()
    }

    pub fn standing_of(&self, key: &ParticipantKey) -> Option<ParticipantStanding> {
        self.records.get(key).map(|record| record.standing)
    }

    /// Hạng hiện tại; `None` nếu chưa có câu đúng nào.
    pub fn position_of(&self, key: &ParticipantKey) -> Option<Rank> {
        self.rank_map().remove(key)
    }

    pub fn ranked_participants_count(&self) -> usize {
        self.records
            .values()
            .filter(|record| record.standing.has_scored())
            .count()
    }

    /// Mọi người đã có điểm, theo tie-break đã khóa.
    pub fn ranked(&self) -> Result<Vec<LeaderboardEntry>, ValidationError> {
        self.sorted_scored()
            .into_iter()
            .enumerate()
            .map(|(index, record)| {
                LeaderboardEntry::new(
                    rank_at(index)?,
                    self.previous_ranks.get(&record.participant.key()).copied(),
                    record.participant.clone(),
                    record.standing,
                )
            })
            .collect()
    }

    /// Top `limit` (tối đa 50 theo contract) kèm tổng số người được xếp hạng.
    pub fn top(&self, limit: usize) -> Result<LeaderboardView, ValidationError> {
        let mut entries = self.ranked()?;
        let ranked_count = entries.len();
        entries.truncate(limit.min(MAX_LEADERBOARD_ENTRIES));
        LeaderboardView::new(entries, to_count(ranked_count)?)
    }

    fn sorted_scored(&self) -> Vec<&ParticipantRecord> {
        let mut scored: Vec<&ParticipantRecord> = self
            .records
            .values()
            .filter(|record| record.standing.has_scored())
            .collect();
        scored.sort_by(|left, right| compare_for_ranking(left, right));
        scored
    }

    fn rank_map(&self) -> HashMap<ParticipantKey, Rank> {
        self.sorted_scored()
            .into_iter()
            .enumerate()
            .filter_map(|(index, record)| {
                rank_at(index)
                    .ok()
                    .map(|rank| (record.participant.key(), rank))
            })
            .collect()
    }
}

/// Tie-break (kế hoạch tổng mục 10): tổng điểm cao hơn → nhiều câu đúng hơn → tổng thời gian đúng
/// thấp hơn → tham gia sớm hơn → `platform_user_id` (rồi `platform`) để thứ tự toàn phần.
fn compare_for_ranking(left: &ParticipantRecord, right: &ParticipantRecord) -> Ordering {
    let (left_key, right_key) = (left.participant.key(), right.participant.key());
    right
        .standing
        .total_score
        .cmp(&left.standing.total_score)
        .then_with(|| {
            right
                .standing
                .correct_answers_count
                .cmp(&left.standing.correct_answers_count)
        })
        .then_with(|| {
            left.standing
                .total_correct_response_time_ms
                .cmp(&right.standing.total_correct_response_time_ms)
        })
        .then_with(|| left.join_order.cmp(&right.join_order))
        .then_with(|| left_key.user_id.cmp(&right_key.user_id))
        .then_with(|| left_key.platform.cmp(&right_key.platform))
}

fn rank_at(index: usize) -> Result<Rank, ValidationError> {
    let position = index
        .checked_add(1)
        .and_then(|value| u32::try_from(value).ok());
    position
        .ok_or(ValidationError::Inconsistent {
            rule: "rank exceeds u32",
        })
        .and_then(Rank::new)
}

pub(super) fn to_count(value: usize) -> Result<Count, ValidationError> {
    u32::try_from(value)
        .map_err(|_| ValidationError::Inconsistent {
            rule: "count exceeds u32",
        })
        .and_then(Count::new)
}
