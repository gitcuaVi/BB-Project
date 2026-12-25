import { type CSSProperties, memo } from "react";
import type { QuestionView, RoundResult, RoundView } from "../contract/types.ts";
import { fitQuestion } from "../layout/questionFit.ts";
import { fitRevealedPattern } from "../layout/resultFit.ts";
import { ChoiceList } from "./ChoiceList.tsx";
import { DisplayPattern } from "./DisplayPattern.tsx";

/** Ảnh câu hỏi chỉ tải qua Local API (/assets/*), không bao giờ từ URL bên ngoài. */
export function assetUrl(assetId: string): string {
  return `../assets/${encodeURIComponent(assetId)}`;
}

interface QuestionCardProps {
  readonly question: QuestionView;
  /** Kết quả Engine đã công bố; null khi vòng chưa có kết quả. */
  readonly result: RoundResult | null;
}

/** memo: bình luận và số câu trả lời đổi liên tục, còn câu hỏi thì không, nên không tính lại cỡ chữ. */
const QuestionCard = memo(function QuestionCard({ question, result }: QuestionCardProps) {
  const fit = fitQuestion(question);
  const pattern = result === null ? fit.pattern : fitRevealedPattern(question, result, fit);
  const answer = result?.answer ?? null;
  const sizes = { "--prompt-size": `${fit.promptSize}px`, "--label-size": `${fit.labelSize}px` } as CSSProperties;
  return (
    <section className={`question question--${question.question_type}${answer === null ? "" : " question--answered"}`} style={sizes} aria-live="polite">
      {question.topic !== undefined && <p className="question__topic">{question.topic}</p>}
      <h1 className="question__prompt">{question.prompt}</h1>
      {question.image_asset_id !== undefined && (
        <img className="question__image" src={assetUrl(question.image_asset_id)} alt="" draggable={false} />
      )}
      {question.display_pattern !== undefined && pattern !== null && (
        <DisplayPattern pattern={question.display_pattern} fit={pattern} answer={answer} />
      )}
      {question.choices !== undefined && <ChoiceList choices={question.choices} columns={fit.choiceColumns} answer={answer} />}
    </section>
  );
});

/**
 * Câu hỏi chỉ hiển thị khi đã vào COUNTDOWN; lúc PREPARING chỉ báo đang chuẩn bị. Contract
 * question view không có đáp án, nên Overlay không thể lộ đáp án trước khi công bố.
 */
export function QuestionPanel({ round }: { readonly round: RoundView }) {
  if (round.round_state === "preparing") {
    return (
      <section className="question question--preparing" aria-live="polite">
        <p className="question__number">Câu {round.round_number}</p>
        <p className="question__status">Đang chuẩn bị câu hỏi…</p>
      </section>
    );
  }
  return <QuestionCard question={round.question} result={round.result ?? null} />;
}
