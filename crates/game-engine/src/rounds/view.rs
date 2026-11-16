use super::{RoundCheckpoint, RoundError};
use live_quiz_domain::{
    AssetId, Choice, DurationMs, MonotonicMs, QuestionId, QuestionType, RoundId, RoundResult,
    RoundState,
};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QuestionView {
    pub question_id: QuestionId,
    pub question_type: QuestionType,
    pub prompt: String,
    pub topic: Option<String>,
    pub display_pattern: Option<String>,
    pub choices: Vec<Choice>,
    pub image_asset_id: Option<AssetId>,
    pub duration_ms: DurationMs,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoundView {
    pub round_id: RoundId,
    pub round_number: u16,
    pub round_state: RoundState,
    pub question: QuestionView,
    pub timer_deadline: Option<MonotonicMs>,
    pub result: Option<RoundResult>,
    pub voice_job_id: Option<RoundId>,
    pub buffered_answers: usize,
}
impl RoundCheckpoint {
    pub(crate) fn view(&self, buffered_answers: usize) -> Result<Option<RoundView>, RoundError> {
        self.validate()?;
        if self.state == RoundState::Idle {
            return Ok(None);
        }
        let q = &self.question;
        Ok(Some(RoundView {
            round_id: self.round_id.clone(),
            round_number: self.round_number,
            round_state: self.state,
            question: QuestionView {
                question_id: q.id().clone(),
                question_type: q.question_type(),
                prompt: q.prompt().to_owned(),
                topic: q.topic().map(str::to_owned),
                display_pattern: q.display_pattern().map(str::to_owned),
                choices: q.choices().to_vec(),
                image_asset_id: q.image_asset_id().cloned(),
                duration_ms: q.duration().as_duration(),
            },
            timer_deadline: match self.state {
                RoundState::Countdown => self.countdown_until,
                RoundState::AcceptingAnswers => self.accept_until,
                _ => None,
            },
            result: if matches!(
                self.state,
                RoundState::Announcing | RoundState::ShowingResult
            ) {
                self.result.clone()
            } else {
                None
            },
            voice_job_id: self.voice_status.map(|_| self.round_id.clone()),
            buffered_answers,
        }))
    }
}
