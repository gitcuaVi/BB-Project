import type { QuestionView, RoundState } from "../contract/types.ts";
import { DisplayPattern } from "./DisplayPattern.tsx";

/** Ảnh câu hỏi chỉ tải qua Local API (/assets/*), không bao giờ từ URL bên ngoài. */
export function assetUrl(assetId: string): string {
  return `../assets/${encodeURIComponent(assetId)}`;
}

/**
 * Câu hỏi chỉ hiển thị khi đã vào COUNTDOWN; lúc PREPARING chỉ báo đang chuẩn bị. Contract
 * question view không có đáp án, nên Overlay không thể lộ đáp án trước khi công bố.
 */
export function QuestionPanel({ question, roundState }: { readonly question: QuestionView; readonly roundState: RoundState }) {
  if (roundState === "preparing") {
    return (
      <section className="question question--preparing" aria-live="polite">
        <p className="question__status">Đang chuẩn bị câu hỏi…</p>
      </section>
    );
  }
  const isAnswered = roundState === "announcing" || roundState === "showing_result";
  return (
    <section className={`question question--${question.question_type}${isAnswered ? " question--answered" : ""}`} aria-live="polite">
      {question.topic !== undefined && <p className="question__topic">{question.topic}</p>}
      <h1 className="question__prompt">{question.prompt}</h1>
      {question.image_asset_id !== undefined && (
        <img className="question__image" src={assetUrl(question.image_asset_id)} alt="" draggable={false} />
      )}
      {question.display_pattern !== undefined && <DisplayPattern pattern={question.display_pattern} />}
      {question.choices !== undefined && (
        <ol className="choices">
          {question.choices.map((choice) => (
            <li key={choice.choice_key} className="choices__item">
              <span className="choices__key">{choice.choice_key}</span>
              <span className="choices__label">{choice.label}</span>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
