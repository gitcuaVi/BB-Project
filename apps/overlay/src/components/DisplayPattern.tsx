import type { CSSProperties } from "react";
import { PATTERN_CELL_GAP, PATTERN_ROW_GAP, PATTERN_WORD_GAP, patternWords, revealPattern } from "../layout/patternFit.ts";

interface DisplayPatternProps {
  readonly pattern: string;
  /** Cạnh ngang của một ô, do `fitQuestion` chọn. */
  readonly cellSize: number;
  /** Đáp án Engine đã công bố; null khi chưa có kết quả. */
  readonly answer: string | null;
}

/** Gợi ý ô chữ, ví dụ `L_G____`: `_` là ô trống, dấu cách ngăn các từ. Ô trống lật ra khi công bố. */
export function DisplayPattern({ pattern, cellSize, answer }: DisplayPatternProps) {
  const words = patternWords(pattern);
  const sizes = {
    "--cell-size": `${cellSize}px`,
    "--cell-gap": `${PATTERN_CELL_GAP}px`,
    "--word-gap": `${PATTERN_WORD_GAP}px`,
    "--row-gap": `${PATTERN_ROW_GAP}px`,
  } as CSSProperties;
  return (
    <div className="pattern" role="img" aria-label={`Gợi ý ${words.flat().length} ký tự`} style={sizes}>
      {revealPattern(words, answer).map((word, wordIndex) => (
        <span key={wordIndex} className="pattern__word">
          {word.map((cell, index) => (
            <span key={index} className={`pattern__cell pattern__cell--${cell.kind}`} style={{ "--cell-index": index } as CSSProperties}>
              {cell.letter}
            </span>
          ))}
        </span>
      ))}
    </div>
  );
}
