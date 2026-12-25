import type { CSSProperties } from "react";
import { type PatternFit, patternWords, revealPattern } from "../layout/patternFit.ts";

interface DisplayPatternProps {
  readonly pattern: string;
  /** Cỡ ô và khoảng cách do `fitQuestion` hoặc `fitRevealedPattern` chọn. */
  readonly fit: PatternFit;
  /** Đáp án Engine đã công bố; null khi chưa có kết quả. */
  readonly answer: string | null;
}

/** Gợi ý ô chữ, ví dụ `L_G____`: `_` là ô trống, dấu cách ngăn các từ. Ô trống lật ra khi công bố. */
export function DisplayPattern({ pattern, fit, answer }: DisplayPatternProps) {
  const words = patternWords(pattern);
  const sizes = {
    "--cell-size": `${fit.cellSize}px`,
    "--cell-gap": `${fit.cellGap}px`,
    "--word-gap": `${fit.wordGap}px`,
    "--row-gap": `${fit.rowGap}px`,
    "--pattern-width": `${fit.width}px`,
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
