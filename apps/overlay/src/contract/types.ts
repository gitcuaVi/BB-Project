/**
 * Tên kiểu dùng trong Overlay, trỏ tới types sinh từ contracts/json-schema
 * (@live-quiz-studio/contracts-ts). Không định nghĩa lại hình dạng ở đây.
 */
import type {
  AnswerStats as GeneratedAnswerStats,
  Comment,
  Connector,
  Effect,
  GameSnapshot as GeneratedGameSnapshot,
  Leaderboard,
  LeaderboardEntry as GeneratedLeaderboardEntry,
  OverlayDelta as GeneratedOverlayDelta,
  Participant as GeneratedParticipant,
  Question,
  Round,
  RoundResult as GeneratedRoundResult,
  RoundWinner as GeneratedRoundWinner,
  Session,
  StateSyncClientMessage as GeneratedStateSyncClientMessage,
  Timer,
  Voice,
  VoiceJob as GeneratedVoiceJob,
} from "@live-quiz-studio/contracts-ts";

export type Participant = GeneratedParticipant;
export type Platform = Participant["platform"];
export type SessionView = Session;
export type QuestionView = Question;
export type QuestionType = Question["question_type"];
export type TimerView = Timer;
export type AnswerStats = GeneratedAnswerStats;
export type RoundWinner = GeneratedRoundWinner;
export type RoundResult = GeneratedRoundResult;
export type RoundView = Round;
export type RoundState = Round["round_state"];
export type LeaderboardEntry = GeneratedLeaderboardEntry;
export type LeaderboardView = Leaderboard;
export type CommentView = Comment;
export type VoiceJob = GeneratedVoiceJob;
export type VoiceView = Voice;
export type ConnectorView = Connector;
export type EffectView = Effect;

export type GameSnapshot = GeneratedGameSnapshot;
export type OverlayDelta = GeneratedOverlayDelta;
export type StreamMessage = GameSnapshot | OverlayDelta;
export type StateSyncClientMessage = GeneratedStateSyncClientMessage;
export type ResyncReason = NonNullable<StateSyncClientMessage["resync_reason"]>;
