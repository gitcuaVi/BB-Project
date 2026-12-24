import type { QuestionView, TimerView } from "../contract/types.ts";
import type { ClockAnchor } from "../sync/overlayState.ts";
import { type FrameClock, TimerBar } from "./TimerBar.tsx";

interface AnswerClockProps {
  readonly timer: TimerView;
  readonly clock: ClockAnchor;
  readonly question: QuestionView;
  /** Số câu trả lời Engine đã nhận. Số người đúng không có ở đây vì chưa được công bố. */
  readonly answerCount: number;
  readonly frameClock: FrameClock;
}

const choiceKeys = new Intl.ListFormat("vi", { type: "disjunction" });

/** Domain chỉ tính bình luận đúng bằng đáp án ("đáp án B" không tính), nên nói rõ người xem cần gõ gì. */
function answerHint(question: QuestionView): string {
  if (question.choices !== undefined) return `Chỉ gõ ${choiceKeys.format(question.choices.map((choice) => choice.choice_key))}`;
  return question.question_type === "exact_number" ? "Chỉ gõ con số vào chat" : "Chỉ gõ đáp án vào chat";
}

/** Đồng hồ kèm lời hướng dẫn và số câu trả lời đã nhận. */
export function AnswerClock({ timer, clock, question, answerCount, frameClock }: AnswerClockProps) {
  const isAccepting = timer.phase === "accepting_answers";
  return (
    <section className="clock">
      <TimerBar timer={timer} clock={clock} frameClock={frameClock} />
      <p className="clock__caption">
        <span className="clock__hint">{isAccepting ? answerHint(question) : "Chuẩn bị, chưa nhận đáp án"}</span>
        {isAccepting && answerCount > 0 && <span className="clock__answers">{`${answerCount.toLocaleString("vi-VN")} câu trả lời`}</span>}
      </p>
    </section>
  );
}
