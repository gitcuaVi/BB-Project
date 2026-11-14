import type { RoundResult, RoundState } from "../contract/types.ts";

function formatSeconds(milliseconds: number): string {
  return (milliseconds / 1000).toLocaleString("vi-VN", { minimumFractionDigits: 1, maximumFractionDigits: 2 });
}

/** Trạng thái giữa các pha và kết quả. Kết quả chỉ có từ ANNOUNCING (contract không gửi sớm hơn). */
export function RoundStatus({ roundState, result }: { readonly roundState: RoundState; readonly result: RoundResult | undefined }) {
  if (roundState === "scoring") {
    return (
      <section className="status status--scoring" aria-live="polite">
        Hết giờ! Đang chấm…
      </section>
    );
  }
  if ((roundState === "announcing" || roundState === "showing_result") && result !== undefined) {
    return (
      <section className="result" aria-live="polite">
        <p className="result__label">Đáp án</p>
        <p className="result__answer">{result.answer}</p>
        {result.winner !== null ? (
          <p className="result__winner">
            <span className="result__winner-name">{result.winner.participant.display_name}</span>
            <span className="result__winner-detail">
              được hệ thống ghi nhận đúng nhanh nhất · {formatSeconds(result.winner.response_time_ms)} giây · +{result.winner.round_score}
            </span>
          </p>
        ) : (
          <p className="result__winner result__winner--none">Chưa có ai trả lời đúng</p>
        )}
        <p className="result__counts">
          {result.correct_users_count} / {result.unique_participants_count} người trả lời đúng
        </p>
        {result.explanation !== undefined && <p className="result__explanation">{result.explanation}</p>}
      </section>
    );
  }
  return null;
}
