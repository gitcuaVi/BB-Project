use super::RoundError;
use crate::PackageId;
use live_quiz_domain::{
    DurationMs, Leaderboard, MonotonicMs, Question, RoundId, RoundResult, RoundState, SessionId,
};
use live_quiz_domain::{
    ids::ClockEpochId, leaderboard::LeaderboardSnapshot, recovery::EventSequence,
    scoring::AnswerWindow,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "TimingRecord")]
pub struct RoundTiming {
    pub(crate) countdown_ms: DurationMs,
    pub(crate) voice_timeout_ms: DurationMs,
}
impl RoundTiming {
    pub fn standard() -> Result<Self, RoundError> {
        Self::new(DurationMs::new(3000)?, DurationMs::new(15000)?)
    }
    pub fn new(countdown_ms: DurationMs, voice_timeout_ms: DurationMs) -> Result<Self, RoundError> {
        if countdown_ms.get() > 10000 || !(1..=120000).contains(&voice_timeout_ms.get()) {
            return Err(RoundError::InvalidTiming);
        }
        Ok(Self {
            countdown_ms,
            voice_timeout_ms,
        })
    }
    pub fn countdown_ms(self) -> DurationMs {
        self.countdown_ms
    }
    pub fn voice_timeout_ms(self) -> DurationMs {
        self.voice_timeout_ms
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TimingRecord {
    countdown_ms: DurationMs,
    voice_timeout_ms: DurationMs,
}
impl TryFrom<TimingRecord> for RoundTiming {
    type Error = RoundError;
    fn try_from(v: TimingRecord) -> Result<Self, Self::Error> {
        Self::new(v.countdown_ms, v.voice_timeout_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "CheckpointRecord")]
pub struct RoundCheckpoint {
    pub(crate) session_id: SessionId,
    pub(crate) package_id: PackageId,
    pub(crate) session_revision: EventSequence,
    pub(crate) sequence: EventSequence,
    pub(crate) round_id: RoundId,
    pub(crate) round_number: u16,
    pub(crate) question: Question,
    pub(crate) epoch: ClockEpochId,
    pub(crate) state: RoundState,
    pub(crate) last_monotonic: MonotonicMs,
    pub(crate) countdown_until: Option<MonotonicMs>,
    pub(crate) accept_from: Option<MonotonicMs>,
    pub(crate) accept_until: Option<MonotonicMs>,
    pub(crate) closed_at: Option<MonotonicMs>,
    pub(crate) voice_deadline: Option<MonotonicMs>,
    pub(crate) voice_status: Option<super::VoiceCompletion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) replay_voice_job_id: Option<RoundId>,
    pub(crate) result: Option<RoundResult>,
    pub(crate) leaderboard: LeaderboardSnapshot,
    pub(crate) skipped: bool,
    pub(crate) timing: RoundTiming,
}
impl RoundCheckpoint {
    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }
    pub fn package_id(&self) -> &PackageId {
        &self.package_id
    }
    pub fn session_revision(&self) -> EventSequence {
        self.session_revision
    }
    pub fn sequence(&self) -> EventSequence {
        self.sequence
    }
    pub fn round_id(&self) -> &RoundId {
        &self.round_id
    }
    pub fn round_number(&self) -> u16 {
        self.round_number
    }
    /// Internal content, including answer. Never use this checkpoint as an overlay payload.
    pub fn question(&self) -> &Question {
        &self.question
    }
    pub fn state(&self) -> RoundState {
        self.state
    }
    pub fn epoch(&self) -> &ClockEpochId {
        &self.epoch
    }
    pub fn accept_from(&self) -> Option<MonotonicMs> {
        self.accept_from
    }
    pub fn accept_until(&self) -> Option<MonotonicMs> {
        self.accept_until
    }
    pub fn leaderboard(&self) -> &LeaderboardSnapshot {
        &self.leaderboard
    }
    pub fn result(&self) -> Option<&RoundResult> {
        self.result.as_ref()
    }
    pub fn voice_status(&self) -> Option<super::VoiceCompletion> {
        self.voice_status
    }
    pub fn voice_job_id(&self) -> Option<&RoundId> {
        self.voice_status
            .map(|_| self.replay_voice_job_id.as_ref().unwrap_or(&self.round_id))
    }
    pub fn is_finished(&self) -> bool {
        matches!(self.state, RoundState::Idle | RoundState::ShowingResult)
    }
    pub(crate) fn window(&self) -> Result<AnswerWindow, RoundError> {
        Ok(AnswerWindow::new(
            self.accept_from.ok_or(RoundError::InvalidCheckpoint)?,
            self.accept_until.ok_or(RoundError::InvalidCheckpoint)?,
        )?)
    }
    pub fn validate(&self) -> Result<(), RoundError> {
        RoundTiming::new(self.timing.countdown_ms, self.timing.voice_timeout_ms)?;
        Leaderboard::restore(self.leaderboard.clone())?;
        if self.leaderboard.participants.len() > crate::snapshot::MAX_SESSION_PARTICIPANTS
            || self.leaderboard.next_join_order != self.leaderboard.participants.len() as u64
            || self.leaderboard.applied_round_ids.len() > usize::from(self.round_number)
        {
            return Err(RoundError::InvalidCheckpoint);
        }
        if self.sequence == EventSequence::ZERO
            || self.session_revision == EventSequence::ZERO
            || !(1..=500).contains(&self.round_number)
            || !self.question.is_enabled()
        {
            return Err(RoundError::InvalidCheckpoint);
        }
        let scored = matches!(
            self.state,
            RoundState::Announcing | RoundState::ShowingResult
        );
        if scored != self.result.is_some()
            || (self.replay_voice_job_id.is_some() && !scored)
            || self.replay_voice_job_id.as_ref() == Some(&self.round_id)
            || scored != self.leaderboard.applied_round_ids.contains(&self.round_id)
            || (self.state == RoundState::Idle) != self.skipped
        {
            return Err(RoundError::InvalidCheckpoint);
        }
        match self.state {
            RoundState::Idle | RoundState::Preparing => {
                if self.countdown_until.is_some()
                    || self.accept_from.is_some()
                    || self.accept_until.is_some()
                    || self.closed_at.is_some()
                    || self.voice_deadline.is_some()
                    || self.voice_status.is_some()
                {
                    return Err(RoundError::InvalidCheckpoint);
                }
            }
            _ => {
                let window = self.window()?;
                if self.countdown_until != Some(window.accept_from())
                    || window.length_ms() != self.question.duration().as_duration().get()
                {
                    return Err(RoundError::InvalidCheckpoint);
                }
                if matches!(
                    self.state,
                    RoundState::Scoring | RoundState::Announcing | RoundState::ShowingResult
                ) {
                    let closed = self.closed_at.ok_or(RoundError::InvalidCheckpoint)?;
                    if closed < window.accept_from() || closed > window.accept_until() {
                        return Err(RoundError::InvalidCheckpoint);
                    }
                } else if self.closed_at.is_some() {
                    return Err(RoundError::InvalidCheckpoint);
                }
                if scored {
                    if self.voice_deadline.is_none()
                        || self.voice_status.is_none()
                        || (self.state == RoundState::Announcing)
                            != (self.voice_status == Some(super::VoiceCompletion::Queued))
                    {
                        return Err(RoundError::InvalidCheckpoint);
                    }
                } else if self.voice_deadline.is_some() || self.voice_status.is_some() {
                    return Err(RoundError::InvalidCheckpoint);
                }
            }
        }
        Ok(())
    }

    /// Admission can advance the observed clock without a round transition. A periodic
    /// checkpoint may retain that observation within the original answer window only.
    pub(crate) fn validate_checkpoint_extension(&self, journal: &Self) -> Result<(), RoundError> {
        let mut expected = journal.clone();
        if self.state == RoundState::AcceptingAnswers
            && self.last_monotonic >= journal.last_monotonic
            && self
                .accept_until
                .is_some_and(|until| self.last_monotonic <= until)
        {
            expected.last_monotonic = self.last_monotonic;
        }
        if self != &expected {
            return Err(RoundError::InvalidCheckpoint);
        }
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckpointRecord {
    session_id: SessionId,
    package_id: PackageId,
    session_revision: EventSequence,
    sequence: EventSequence,
    round_id: RoundId,
    round_number: u16,
    question: Question,
    epoch: ClockEpochId,
    state: RoundState,
    last_monotonic: MonotonicMs,
    countdown_until: Option<MonotonicMs>,
    accept_from: Option<MonotonicMs>,
    accept_until: Option<MonotonicMs>,
    closed_at: Option<MonotonicMs>,
    voice_deadline: Option<MonotonicMs>,
    voice_status: Option<super::VoiceCompletion>,
    #[serde(default)]
    replay_voice_job_id: Option<RoundId>,
    result: Option<RoundResult>,
    leaderboard: LeaderboardSnapshot,
    skipped: bool,
    timing: RoundTiming,
}
impl TryFrom<CheckpointRecord> for RoundCheckpoint {
    type Error = RoundError;
    fn try_from(v: CheckpointRecord) -> Result<Self, Self::Error> {
        let mut r = Self {
            session_id: v.session_id,
            package_id: v.package_id,
            session_revision: v.session_revision,
            sequence: v.sequence,
            round_id: v.round_id,
            round_number: v.round_number,
            question: v.question,
            epoch: v.epoch,
            state: v.state,
            last_monotonic: v.last_monotonic,
            countdown_until: v.countdown_until,
            accept_from: v.accept_from,
            accept_until: v.accept_until,
            closed_at: v.closed_at,
            voice_deadline: v.voice_deadline,
            voice_status: v.voice_status,
            replay_voice_job_id: v.replay_voice_job_id,
            result: v.result,
            leaderboard: v.leaderboard,
            skipped: v.skipped,
            timing: v.timing,
        };
        r.validate()?;
        r.leaderboard = Leaderboard::restore(r.leaderboard)?.snapshot();
        Ok(r)
    }
}
