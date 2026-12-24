import type { CSSProperties } from "react";
import type { QuestionView, RoundResult, RoundState, RoundWinner } from "../contract/types.ts";
import { answerFontSize } from "../layout/questionFit.ts";
import { displayName } from "../text/displayName.ts";
import { Avatar } from "./Avatar.tsx";

type Choices = NonNullable<QuestionView["choices"]>;

interface RoundStatusProps {
  readonly roundState: RoundState;
  readonly result: RoundResult | undefined;
  readonly choices?: QuestionView["choices"];
}

function formatSeconds(milliseconds: number): string {
  return (milliseconds / 1000).toLocaleString("vi-VN", { minimumFractionDigits: 1, maximumFractionDigits: 2 });
}

/** Câu trắc nghiệm chỉ có đáp án là chữ cái; kèm nhãn để người xem không phải dò lại danh sách. */
function answerText(answer: string, choices: Choices): string {
  const choice = choices.find((candidate) => candidate.choice_key === answer);
  return choice === undefined ? answer : `${choice.choice_key} · ${choice.label}`;
}

function WinnerLine({ winner }: { readonly winner: RoundWinner }) {
  return (
    <div className="result__winner">
      <Avatar participant={winner.participant} size={96} />
      <p className="result__winner-text">
        <span className="result__winner-name">{displayName(winner.participant)}</span>
        <span className="result__winner-detail">được hệ thống ghi nhận đúng nhanh nhất</span>
      </p>
      <p className="result__winner-figures">
        <span className="result__winner-score">+{winner.round_score.toLocaleString("vi-VN")}</span>
        <span className="result__winner-time">{formatSeconds(winner.response_time_ms)} giây</span>
      </p>
    </div>
  );
}

function ResultCard({ result, choices }: { readonly result: RoundResult; readonly choices: Choices }) {
  const { correct_users_count: correct, unique_participants_count: participants } = result;
  const answer = answerText(result.answer, choices);
  return (
    <section className="result" aria-live="polite">
      <div className="result__headline">
        <p className="result__label">Đáp án</p>
        <p className="result__answer" style={{ fontSize: answerFontSize(answer) }}>{answer}</p>
      </div>
      {result.winner !== null ? <WinnerLine winner={result.winner} /> : <p className="result__nobody">Chưa có ai trả lời đúng</p>}
      <div className="result__counts" style={{ "--correct-share": participants === 0 ? 0 : correct / participants } as CSSProperties}>
        <p className="result__counts-text">
          {correct.toLocaleString("vi-VN")} / {participants.toLocaleString("vi-VN")} người trả lời đúng
        </p>
      </div>
      {result.explanation !== undefined && <p className="result__explanation">{result.explanation}</p>}
    </section>
  );
}

/** Trạng thái giữa các pha và kết quả. Kết quả chỉ có từ ANNOUNCING (contract không gửi sớm hơn). */
export function RoundStatus({ roundState, result, choices = [] }: RoundStatusProps) {
  if (roundState === "scoring") {
    return (
      <section className="status status--scoring" aria-live="polite">
        Hết giờ! Đang chấm…
      </section>
    );
  }
  if ((roundState === "announcing" || roundState === "showing_result") && result !== undefined) {
    return <ResultCard result={result} choices={choices} />;
  }
  return null;
}
