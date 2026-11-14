/**
 * Kiểu đọc của Overlay cho GameSnapshot / OverlayDelta / StateSyncClientMessage v1.
 *
 * Viết tay tạm thời cho tới khi có generated types (work package 13.01 contracts-ts). Không tin
 * kiểu này một mình: mọi message từ mạng đều qua validator sinh từ schema (`validate.ts`) trước khi
 * được cast sang kiểu dưới đây.
 */

export type Platform = "youtube" | "tiktok" | "simulator";
export type SessionState = "active" | "paused" | "completed" | "aborted";
export type RoundState = "preparing" | "countdown" | "accepting_answers" | "scoring" | "announcing" | "showing_result";
export type QuestionType = "exact_word" | "multiple_choice" | "exact_number" | "image_word";
export type ConnectorHealth = "connected" | "degraded" | "reconnecting" | "unauthorized" | "unsupported" | "disconnected";

export interface Participant {
  readonly platform: Platform;
  readonly platform_user_id: string;
  readonly display_name: string;
  readonly avatar_url?: string;
}

export interface SessionView {
  readonly session_id: string;
  readonly session_state: SessionState;
  readonly game_pack: { readonly game_pack_id: string; readonly game_pack_version: string; readonly title: string };
  readonly completed_rounds_count: number;
  readonly total_questions_count?: number;
}

export interface Choice {
  readonly choice_key: "A" | "B" | "C" | "D";
  readonly label: string;
}

export interface QuestionView {
  readonly question_id: string;
  readonly question_type: QuestionType;
  readonly topic?: string;
  readonly prompt: string;
  readonly display_pattern?: string;
  readonly choices?: readonly Choice[];
  readonly image_asset_id?: string;
}

export interface TimerView {
  readonly phase: "countdown" | "accepting_answers";
  readonly starts_at_monotonic_ms: number;
  readonly ends_at_monotonic_ms: number;
}

export interface AnswerStats {
  readonly unique_participants_count: number;
  readonly accepted_comment_count: number;
  readonly correct_users_count: number;
}

export interface RoundWinner {
  readonly participant: Participant;
  readonly response_time_ms: number;
  readonly round_score: number;
}

export interface RoundResult {
  readonly answer: string;
  readonly explanation?: string;
  readonly winner: RoundWinner | null;
  readonly correct_users_count: number;
  readonly unique_participants_count: number;
  readonly accepted_comment_count: number;
}

export interface RoundView {
  readonly round_id: string;
  readonly round_number: number;
  readonly round_state: RoundState;
  readonly question: QuestionView;
  readonly timer: TimerView | null;
  readonly answer_stats: AnswerStats;
  readonly result?: RoundResult;
}

export interface LeaderboardEntry {
  readonly rank: number;
  readonly previous_rank?: number;
  readonly participant: Participant;
  readonly total_score: number;
  readonly correct_answers_count: number;
  readonly total_correct_response_time_ms: number;
}

export interface LeaderboardView {
  readonly entries: readonly LeaderboardEntry[];
  readonly ranked_participants_count: number;
}

export interface CommentView {
  readonly comment_id: string;
  readonly participant: Participant;
  readonly text_visibility: "visible" | "masked";
  readonly text?: string;
  readonly verdict?: "correct" | "incorrect" | "ignored";
}

export interface VoiceJob {
  readonly voice_job_id: string;
  readonly round_id: string;
  readonly status: "queued" | "generating" | "playing" | "completed" | "failed" | "cancelled" | "timed_out";
  readonly voice_source?: "openai_realtime" | "local_tts" | "prerecorded_clip";
}

export interface VoiceView {
  readonly is_ai_voice_enabled: boolean;
  readonly current_job: VoiceJob | null;
}

export interface ConnectorView {
  readonly platform: Platform;
  readonly status: ConnectorHealth;
  readonly error_code?: string;
}

export interface EffectView {
  readonly effect_id: string;
  readonly effect_type: "round_started" | "time_up" | "correct_answer" | "winner_revealed" | "gift_received";
  readonly round_id?: string;
  readonly participant?: Participant;
  readonly gift?: { readonly gift_name: string; readonly gift_count: number };
}

interface StreamMessageBase {
  readonly schema_version: 1;
  readonly stream_id: string;
  readonly sequence_number: number;
  readonly server_monotonic_ms: number;
}

export interface GameSnapshot extends StreamMessageBase {
  readonly message_type: "snapshot";
  readonly snapshot_version: number;
  readonly generated_at: string;
  readonly session: SessionView | null;
  readonly round: RoundView | null;
  readonly leaderboard: LeaderboardView;
  readonly recent_comments: readonly CommentView[];
  readonly voice: VoiceView;
  readonly connectors: readonly ConnectorView[];
}

export type DeltaPayload =
  | { readonly delta_type: "session_updated"; readonly payload: { readonly session: SessionView | null } }
  | { readonly delta_type: "round_updated"; readonly payload: { readonly round: RoundView | null } }
  | { readonly delta_type: "round_timer_updated"; readonly payload: { readonly round_id: string; readonly timer: TimerView | null } }
  | { readonly delta_type: "answer_stats_updated"; readonly payload: { readonly round_id: string; readonly answer_stats: AnswerStats } }
  | { readonly delta_type: "comment_added"; readonly payload: { readonly comment: CommentView } }
  | { readonly delta_type: "leaderboard_updated"; readonly payload: { readonly leaderboard: LeaderboardView } }
  | { readonly delta_type: "effect_triggered"; readonly payload: { readonly effect: EffectView } }
  | { readonly delta_type: "voice_updated"; readonly payload: { readonly voice: VoiceView } }
  | { readonly delta_type: "connector_status_updated"; readonly payload: { readonly connector: ConnectorView } };

export type OverlayDelta = StreamMessageBase & { readonly message_type: "delta"; readonly emitted_at: string } & DeltaPayload;

export type StreamMessage = GameSnapshot | OverlayDelta;

export type ResyncReason = "sequence_gap" | "stream_changed" | "apply_failed";

export type StateSyncClientMessage =
  | { readonly schema_version: 1; readonly message_type: "hello" }
  | {
      readonly schema_version: 1;
      readonly message_type: "hello";
      readonly last_stream_id: string;
      readonly last_applied_sequence_number: number;
    }
  | {
      readonly schema_version: 1;
      readonly message_type: "resync_request";
      readonly last_stream_id: string;
      readonly last_applied_sequence_number: number;
      readonly resync_reason: ResyncReason;
    };
