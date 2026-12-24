import type { QuestionView } from "../contract/types.ts";

interface ChoiceListProps {
  readonly choices: NonNullable<QuestionView["choices"]>;
  readonly columns: 1 | 2;
  /** Chữ cái Engine đã công bố; null khi chưa có kết quả. */
  readonly answer: string | null;
}

/** Lựa chọn A–D. Chỉ tô đúng/sai sau khi Engine công bố đáp án. */
export function ChoiceList({ choices, columns, answer }: ChoiceListProps) {
  const isAnnounced = choices.some((choice) => choice.choice_key === answer);
  const verdict = (key: string) => {
    if (!isAnnounced) return "";
    return key === answer ? " choices__item--correct" : " choices__item--wrong";
  };
  return (
    <ol className={`choices${columns === 2 ? " choices--grid" : ""}`}>
      {choices.map((choice) => (
        <li key={choice.choice_key} className={`choices__item choices__item--${choice.choice_key.toLowerCase()}${verdict(choice.choice_key)}`}>
          <span className="choices__key">{choice.choice_key}</span>
          <span className="choices__label">{choice.label}</span>
        </li>
      ))}
    </ol>
  );
}
