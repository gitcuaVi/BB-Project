/**
 * Ô chữ gợi ý (`L_G____`): chia từ, chọn cỡ ô vừa thẻ và lật đáp án. Pure: chỉ sắp chữ có sẵn trong
 * contract, không chấm đúng sai. Cloud đã kiểm `display_pattern` khớp đáp án theo từng ký tự.
 */
import { graphemes } from "../text/graphemes.ts";

const BLANK = "_";

/** Khoảng cách giữa hai ô, hai từ và hai hàng (px trên canvas 1080), truyền sang CSS. */
export const PATTERN_CELL_GAP = 10;
export const PATTERN_WORD_GAP = 44;
export const PATTERN_ROW_GAP = 14;

const MIN_CELL_SIZE = 24;
const CELL_SIZE_STEP = 2;
const MAX_ROWS = 3;
/** Từ hai hàng trở lên, ô lớn làm thẻ câu hỏi quá cao; ô nhỏ hơn vẫn đọc rõ. */
const MAX_CELL_SIZE_WHEN_WRAPPED = 72;

export type PatternWord = readonly string[];

export interface PatternCell {
  readonly letter: string;
  readonly kind: "given" | "blank" | "revealed";
}

/** Dấu cách ngăn các từ; một từ không bao giờ bị ngắt giữa chừng nếu còn vừa một hàng. */
export function patternWords(pattern: string): readonly PatternWord[] {
  return pattern.split(/\s+/u).filter((word) => word.length > 0).map(graphemes);
}

function wordWidth(cellCount: number, size: number): number {
  return cellCount * size + (cellCount - 1) * PATTERN_CELL_GAP;
}

/** Số hàng khi xếp các từ lần lượt từ trái sang phải; từ dài hơn một hàng được ngắt theo ô. */
export function patternRows(words: readonly PatternWord[], size: number, width: number): number {
  const cellsPerRow = Math.max(1, Math.floor((width + PATTERN_CELL_GAP) / (size + PATTERN_CELL_GAP)));
  let rows = 0;
  let used = width;
  for (const word of words) {
    const needed = wordWidth(word.length, size);
    if (used + PATTERN_WORD_GAP + needed <= width) {
      used += PATTERN_WORD_GAP + needed;
      continue;
    }
    rows += Math.ceil(word.length / cellsPerRow);
    used = Math.min(needed, width);
  }
  return rows;
}

/** Cỡ ô lớn nhất (không quá `maxSize`) mà cả câu gợi ý vẫn vừa bề rộng thẻ và không quá ba hàng. */
export function patternCellSize(words: readonly PatternWord[], width: number, maxSize: number): number {
  for (let size = maxSize; size > MIN_CELL_SIZE; size -= CELL_SIZE_STEP) {
    const rows = patternRows(words, size, width);
    if (rows <= 1 || (rows <= MAX_ROWS && size <= MAX_CELL_SIZE_WHEN_WRAPPED)) return size;
  }
  return MIN_CELL_SIZE;
}

function isSameLetter(left: string, right: string): boolean {
  return left.normalize("NFC").toLocaleLowerCase("vi") === right.normalize("NFC").toLocaleLowerCase("vi");
}

function isAnswerOf(words: readonly PatternWord[], answer: readonly PatternWord[]): boolean {
  return words.length === answer.length && words.every((word, wordIndex) => {
    const letters = answer[wordIndex] ?? [];
    return letters.length === word.length && word.every((cell, index) => cell === BLANK || isSameLetter(cell, letters[index] ?? ""));
  });
}

/** Điền đáp án đã công bố vào ô trống. Đáp án không khớp gợi ý thì giữ nguyên ô trống, không đoán. */
export function revealPattern(words: readonly PatternWord[], answer: string | null): readonly (readonly PatternCell[])[] {
  const answerWords = answer === null ? [] : patternWords(answer);
  const canReveal = answer !== null && isAnswerOf(words, answerWords);
  return words.map((word, wordIndex) => word.map((cell, index): PatternCell => {
    if (cell !== BLANK) return { letter: cell, kind: "given" };
    const letter = canReveal ? answerWords[wordIndex]?.[index] : undefined;
    return letter === undefined ? { letter: "", kind: "blank" } : { letter, kind: "revealed" };
  }));
}
