/**
 * Ô chữ gợi ý (`L_G____`): chia từ, chọn cỡ ô vừa thẻ và lật đáp án. Pure: chỉ sắp chữ có sẵn trong
 * contract, không chấm đúng sai. Cloud đã kiểm `display_pattern` khớp đáp án theo từng ký tự.
 */
import { graphemes } from "../text/graphemes.ts";

const BLANK = "_";

/** Chiều cao của ô so với bề rộng; khớp với question.css. */
const CELL_ASPECT = 1.16;
const CELL_SIZE_STEP = 2;
/** Từ hai hàng trở lên, ô lớn làm thẻ câu hỏi quá cao; ô nhỏ hơn vẫn đọc rõ. */
const MAX_CELL_SIZE_WHEN_WRAPPED = 72;
/** Một từ nằm trên hai hàng trông như hai từ, nên chỉ ngắt khi muốn liền thì ô phải nhỏ hơn mức này. */
const MIN_WHOLE_WORD_CELL_SIZE = 40;

export type PatternWord = readonly string[];

export interface PatternCell {
  readonly letter: string;
  readonly kind: "given" | "blank" | "revealed";
}

/** Chỗ dành cho cả khối ô chữ (px trên canvas 1080) và khoảng cỡ ô được chọn. */
export interface PatternRoom {
  readonly width: number;
  readonly height: number;
  readonly minCellSize: number;
  readonly maxCellSize: number;
}

/** Cỡ ô và khoảng cách đã chọn (px trên canvas 1080), truyền sang CSS. */
export interface PatternFit extends TileSizes {
  /** Hẹp vừa đủ cho số hàng đã chọn, nên các hàng dài gần bằng nhau như `text-wrap: balance`. */
  readonly width: number;
}

interface TileSizes {
  readonly cellSize: number;
  readonly cellGap: number;
  readonly wordGap: number;
  readonly rowGap: number;
}

/** Dấu cách ngăn các từ. */
export function patternWords(pattern: string): readonly PatternWord[] {
  return pattern.split(/\s+/u).filter((word) => word.length > 0).map(graphemes);
}

/** Ô nhỏ đứng gần nhau hơn, nên câu dài được ô lớn hơn mà các từ vẫn tách rõ. */
function tileSizes(cellSize: number): TileSizes {
  return {
    cellSize,
    cellGap: Math.max(4, Math.round(cellSize * 0.1)),
    wordGap: Math.round(cellSize * 0.46),
    rowGap: Math.max(8, Math.round(cellSize * 0.15)),
  };
}

function wordWidth(cellCount: number, { cellSize, cellGap }: TileSizes): number {
  return cellCount * cellSize + (cellCount - 1) * cellGap;
}

/** Số hàng khi xếp các từ lần lượt từ trái sang phải; từ dài hơn một hàng được ngắt theo ô. */
function countRows(words: readonly PatternWord[], tiles: TileSizes, width: number): number {
  const cellsPerRow = Math.max(1, Math.floor((width + tiles.cellGap) / (tiles.cellSize + tiles.cellGap)));
  let rows = 0;
  let used = width;
  for (const word of words) {
    const needed = wordWidth(word.length, tiles);
    if (used + tiles.wordGap + needed <= width) {
      used += tiles.wordGap + needed;
      continue;
    }
    rows += Math.ceil(word.length / cellsPerRow);
    used = Math.min(needed, width);
  }
  return rows;
}

function balancedWidth(words: readonly PatternWord[], tiles: TileSizes, width: number): number {
  const rows = countRows(words, tiles, width);
  let balanced = width;
  while (balanced > tiles.cellSize && countRows(words, tiles, balanced - 1) === rows) balanced -= 1;
  return balanced;
}

/** Các cỡ ô từ lớn tới nhỏ. */
function tilesBetween(largest: number, smallest: number): readonly TileSizes[] {
  const count = Math.max(0, Math.floor((largest - smallest) / CELL_SIZE_STEP) + 1);
  return Array.from({ length: count }, (_unused, step) => tileSizes(largest - step * CELL_SIZE_STEP));
}

/** Ô lớn nhất mà cả gợi ý vẫn vừa chỗ; null khi ô nhỏ nhất cũng không vừa. */
export function fitPattern(words: readonly PatternWord[], room: PatternRoom): PatternFit | null {
  const fitsRoom = (tiles: TileSizes) => {
    const rows = countRows(words, tiles, room.width);
    const height = rows * tiles.cellSize * CELL_ASPECT + (rows - 1) * tiles.rowGap;
    return height <= room.height && (rows <= 1 || tiles.cellSize <= MAX_CELL_SIZE_WHEN_WRAPPED);
  };
  const keepsWordsWhole = (tiles: TileSizes) => words.every((word) => wordWidth(word.length, tiles) <= room.width);
  const whole = tilesBetween(room.maxCellSize, MIN_WHOLE_WORD_CELL_SIZE).filter(keepsWordsWhole);
  const wholeAndLarge = whole.filter(({ cellSize }) => cellSize >= room.minCellSize);
  // Từ dài được nhỏ hơn mức tối thiểu của chỗ này nếu nhờ vậy mà còn liền một hàng.
  const preferred = wholeAndLarge.length > 0 ? wholeAndLarge : whole;
  const tiles = [...preferred, ...tilesBetween(room.maxCellSize, room.minCellSize)].find(fitsRoom);
  return tiles === undefined ? null : { ...tiles, width: balancedWidth(words, tiles, room.width) };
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
