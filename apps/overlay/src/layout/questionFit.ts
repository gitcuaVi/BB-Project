/**
 * Chọn cỡ chữ lớn nhất mà cả thẻ câu hỏi vẫn vừa chỗ còn lại của canvas. Contract cho phép câu hỏi
 * 300 ký tự, bốn nhãn 120 ký tự và gợi ý 100 ô; người xem phải đọc được trọn vẹn, nên chữ nhỏ dần
 * thay vì bị cắt. Các số dưới đây khớp với question.css; layout.browser.test.tsx đo lại trên Chromium.
 */
import type { QuestionView } from "../contract/types.ts";
import { type PatternFit, fitPattern, patternWords } from "./patternFit.ts";
import { estimateLines } from "./textMetrics.ts";

interface TextFit {
  readonly promptSize: number;
  readonly labelSize: number;
  readonly choiceColumns: 1 | 2;
}

export interface QuestionFit extends TextFit {
  /** Ô chữ gợi ý; null khi câu hỏi không có gợi ý. */
  readonly pattern: PatternFit | null;
}

interface FitLevel {
  readonly promptSize: number;
  /** Chữ càng lớn thì càng ít dòng, để câu hỏi không thành một khối đặc. */
  readonly maxPromptLines: number;
  readonly labelSize: number;
  readonly maxCellSize: number;
}

/** 1080 − 2 × 48 (vùng an toàn) − 2 × 40 (đệm của thẻ). */
export const QUESTION_TEXT_WIDTH = 904;
/**
 * Chiều cao tối đa của thẻ ở vùng an toàn chật nhất (tiktok, cao 1260), sau khi trừ header, đồng hồ,
 * một hàng xếp hạng, nhãn giọng AI và khoảng cách giữa các vùng.
 */
const QUESTION_MAX_HEIGHT = 820;
/** Gợi ý dài được thêm hàng thay vì ô tí hon, nhưng không lấn hết chỗ của bảng xếp hạng. */
const PATTERN_MAX_HEIGHT = 330;
/** Ô chữ là phần người xem phải giải, nên câu hỏi nhường cỡ chữ trước khi ô nhỏ hơn tỉ lệ này. */
const MIN_CELL_TO_PROMPT = 0.7;
const SMALLEST_CELL_SIZE = 24;

const READABLE_LEVELS: readonly FitLevel[] = [
  { promptSize: 100, maxPromptLines: 1, labelSize: 44, maxCellSize: 96 },
  { promptSize: 84, maxPromptLines: 2, labelSize: 44, maxCellSize: 96 },
  { promptSize: 70, maxPromptLines: 2, labelSize: 44, maxCellSize: 96 },
  { promptSize: 60, maxPromptLines: 3, labelSize: 40, maxCellSize: 96 },
  { promptSize: 52, maxPromptLines: 4, labelSize: 38, maxCellSize: 84 },
  { promptSize: 46, maxPromptLines: 6, labelSize: 34, maxCellSize: 72 },
  { promptSize: 40, maxPromptLines: 8, labelSize: 30, maxCellSize: 60 },
  { promptSize: 34, maxPromptLines: 10, labelSize: 26, maxCellSize: 48 },
];
/** Chỉ tới lượt khi chữ dài hết mức contract cho phép mà lại toàn chữ rộng (in hoa, chữ Hán, emoji). */
const SMALLEST_LEVEL: FitLevel = { promptSize: 18, maxPromptLines: Infinity, labelSize: 14, maxCellSize: 40 };
const SMALL_LEVELS: readonly FitLevel[] = [
  { promptSize: 28, maxPromptLines: Infinity, labelSize: 22, maxCellSize: 40 },
  { promptSize: 22, maxPromptLines: Infinity, labelSize: 18, maxCellSize: 40 },
  SMALLEST_LEVEL,
];
/** Ảnh cao từ mức này thì nhìn rõ vật trong hình; mức thấp hơn chỉ dùng để giữ chữ còn đọc được. */
const CLEAR_IMAGE_HEIGHT = 280;
const SMALL_IMAGE_HEIGHT = 150;

interface FitAttempt {
  readonly level: FitLevel;
  readonly imageHeight: number;
}

/** Thử lần lượt: chữ nhỏ dần, rồi ảnh nhỏ lại, cuối cùng mới tới chữ rất nhỏ. */
const ATTEMPTS: readonly FitAttempt[] = [
  ...READABLE_LEVELS.map((level) => ({ level, imageHeight: CLEAR_IMAGE_HEIGHT })),
  ...READABLE_LEVELS.map((level) => ({ level, imageHeight: SMALL_IMAGE_HEIGHT })),
  ...SMALL_LEVELS.map((level) => ({ level, imageHeight: SMALL_IMAGE_HEIGHT })),
];

const CARD_PADDING = 28 + 40;
const CARD_GAP = 20;
const TOPIC_HEIGHT = 44;
const TEXT_LINE_HEIGHT = 1.18;

const CHOICE_GAP = 14;
const CHOICE_KEY_SIZE = 66;
const CHOICE_PADDING_BLOCK = 12 + 18;
/** Đệm trái phải, ô chữ cái và khoảng cách tới nhãn. */
const CHOICE_CHROME_WIDTH = 14 + CHOICE_KEY_SIZE + 20 + 24;
/** Nhãn dài hơn mức này ở hai cột thì chữ quá nhỏ, nên chuyển sang một cột. */
const GRID_LABEL_SIZES = [44, 40, 36] as const;

function gridLabelSize(labels: readonly string[]): number | undefined {
  const width = (QUESTION_TEXT_WIDTH - CHOICE_GAP) / 2 - CHOICE_CHROME_WIDTH;
  return GRID_LABEL_SIZES.find((size) => labels.every((label) => estimateLines(label, size, width) === 1));
}

function choicesHeight(labels: readonly string[], labelSize: number, columns: 1 | 2): number {
  const width = (QUESTION_TEXT_WIDTH - (columns - 1) * CHOICE_GAP) / columns - CHOICE_CHROME_WIDTH;
  const heights = labels.map((label) => Math.max(CHOICE_KEY_SIZE, estimateLines(label, labelSize, width) * labelSize * TEXT_LINE_HEIGHT) + CHOICE_PADDING_BLOCK);
  const rows = Math.ceil(labels.length / columns);
  const content = columns === 1 ? heights.reduce((sum, height) => sum + height, 0) : rows * Math.max(...heights);
  return content + (rows - 1) * CHOICE_GAP;
}

/** Chiều cao thẻ khi chưa kể ô chữ gợi ý. */
function heightWithoutPattern(question: QuestionView, text: TextFit, imageHeight: number): number {
  const parts = [estimateLines(question.prompt, text.promptSize, QUESTION_TEXT_WIDTH) * text.promptSize * TEXT_LINE_HEIGHT];
  if (question.topic !== undefined) parts.push(TOPIC_HEIGHT);
  if (question.image_asset_id !== undefined) parts.push(imageHeight);
  if (question.choices !== undefined) parts.push(choicesHeight(question.choices.map((choice) => choice.label), text.labelSize, text.choiceColumns));
  return CARD_PADDING + parts.reduce((sum, height) => sum + height, 0) + (parts.length - 1) * CARD_GAP;
}

function fitText(question: QuestionView, level: FitLevel): TextFit {
  const gridSize = gridLabelSize((question.choices ?? []).map((choice) => choice.label));
  return {
    promptSize: level.promptSize,
    labelSize: Math.min(level.labelSize, gridSize ?? level.labelSize),
    choiceColumns: gridSize === undefined ? 1 : 2,
  };
}

function fitHint(pattern: string, level: FitLevel, height: number): PatternFit | null {
  const minCellSize = Math.max(SMALLEST_CELL_SIZE, level.promptSize * MIN_CELL_TO_PROMPT);
  return fitPattern(patternWords(pattern), { width: QUESTION_TEXT_WIDTH, height, minCellSize, maxCellSize: level.maxCellSize });
}

/** Cỡ chữ và ô chữ ở một mức; null khi thẻ sẽ cao quá chỗ còn lại. */
function fitAttempt(question: QuestionView, { level, imageHeight }: FitAttempt): QuestionFit | null {
  if (estimateLines(question.prompt, level.promptSize, QUESTION_TEXT_WIDTH) > level.maxPromptLines) return null;
  const text = fitText(question, level);
  const heightLeft = QUESTION_MAX_HEIGHT - heightWithoutPattern(question, text, imageHeight);
  if (question.display_pattern === undefined) return heightLeft < 0 ? null : { ...text, pattern: null };
  const pattern = fitHint(question.display_pattern, level, Math.min(PATTERN_MAX_HEIGHT, heightLeft - CARD_GAP));
  return pattern === null ? null : { ...text, pattern };
}

export function fitQuestion(question: QuestionView): QuestionFit {
  for (const attempt of ATTEMPTS) {
    const fit = fitAttempt(question, attempt);
    if (fit !== null) return fit;
  }
  const pattern = question.display_pattern === undefined ? null : fitHint(question.display_pattern, SMALLEST_LEVEL, Infinity);
  return { ...fitText(question, SMALLEST_LEVEL), pattern };
}
