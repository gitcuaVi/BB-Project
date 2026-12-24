/**
 * Chọn cỡ chữ lớn nhất mà cả thẻ câu hỏi vẫn vừa chỗ còn lại của canvas. Contract cho phép câu hỏi
 * 300 ký tự, bốn nhãn 120 ký tự và gợi ý 64 ô; người xem phải đọc được trọn vẹn, nên chữ nhỏ dần
 * thay vì bị cắt. Các số dưới đây khớp với question.css; layout.browser.test.tsx đo lại trên Chromium.
 */
import type { QuestionView } from "../contract/types.ts";
import { PATTERN_ROW_GAP, patternCellSize, patternRows, patternWords } from "./patternFit.ts";
import { estimateLines } from "./textMetrics.ts";

export interface QuestionFit {
  readonly promptSize: number;
  readonly labelSize: number;
  readonly choiceColumns: 1 | 2;
  /** Cạnh ngang của một ô chữ gợi ý. */
  readonly cellSize: number;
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

const CELL_ASPECT = 1.16;

const CHOICE_GAP = 14;
const CHOICE_KEY_SIZE = 66;
const CHOICE_PADDING_BLOCK = 12 + 18;
/** Đệm trái phải, ô chữ cái và khoảng cách tới nhãn. */
const CHOICE_CHROME_WIDTH = 14 + CHOICE_KEY_SIZE + 20 + 24;
/** Nhãn dài hơn mức này ở hai cột thì chữ quá nhỏ, nên chuyển sang một cột. */
const GRID_LABEL_SIZES = [44, 40, 36] as const;

const ANSWER_WIDTH = 912;
const ANSWER_SIZES = [76, 60, 48] as const;
const SMALLEST_ANSWER_SIZE = 40;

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

function cardHeight(question: QuestionView, fit: QuestionFit, imageHeight: number): number {
  const parts = [estimateLines(question.prompt, fit.promptSize, QUESTION_TEXT_WIDTH) * fit.promptSize * TEXT_LINE_HEIGHT];
  if (question.topic !== undefined) parts.push(TOPIC_HEIGHT);
  if (question.image_asset_id !== undefined) parts.push(imageHeight);
  if (question.display_pattern !== undefined) {
    const rows = patternRows(patternWords(question.display_pattern), fit.cellSize, QUESTION_TEXT_WIDTH);
    parts.push(rows * fit.cellSize * CELL_ASPECT + (rows - 1) * PATTERN_ROW_GAP);
  }
  if (question.choices !== undefined) parts.push(choicesHeight(question.choices.map((choice) => choice.label), fit.labelSize, fit.choiceColumns));
  return CARD_PADDING + parts.reduce((sum, height) => sum + height, 0) + (parts.length - 1) * CARD_GAP;
}

function fitAtLevel(question: QuestionView, level: FitLevel): QuestionFit {
  const gridSize = gridLabelSize((question.choices ?? []).map((choice) => choice.label));
  return {
    promptSize: level.promptSize,
    labelSize: Math.min(level.labelSize, gridSize ?? level.labelSize),
    choiceColumns: gridSize === undefined ? 1 : 2,
    cellSize: patternCellSize(patternWords(question.display_pattern ?? ""), QUESTION_TEXT_WIDTH, level.maxCellSize),
  };
}

export function fitQuestion(question: QuestionView): QuestionFit {
  const attempt = ATTEMPTS.find(({ level, imageHeight }) => (
    estimateLines(question.prompt, level.promptSize, QUESTION_TEXT_WIDTH) <= level.maxPromptLines
    && cardHeight(question, fitAtLevel(question, level), imageHeight) <= QUESTION_MAX_HEIGHT
  ));
  return fitAtLevel(question, attempt?.level ?? SMALLEST_LEVEL);
}

/** Đáp án công bố: chữ lớn nhất mà vẫn gọn trong hai dòng. */
export function answerFontSize(answer: string): number {
  return ANSWER_SIZES.find((size) => estimateLines(answer, size, ANSWER_WIDTH) <= 2) ?? SMALLEST_ANSWER_SIZE;
}
