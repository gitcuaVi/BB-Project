/**
 * Chia chỗ giữa thẻ câu hỏi và thẻ kết quả lúc công bố. Các số dưới đây khớp với round.css và
 * question.css; layout.browser.test.tsx đo lại trên Chromium.
 */
import type { QuestionView, RoundResult } from "../contract/types.ts";
import { type PatternFit, fitPattern, patternWords } from "./patternFit.ts";
import { QUESTION_TEXT_WIDTH, type QuestionFit } from "./questionFit.ts";
import { estimateLines } from "./textMetrics.ts";

/**
 * Chỗ chung của hai thẻ ở vùng an toàn chật nhất (tiktok, cao 1260), sau khi trừ header, một hàng
 * xếp hạng, nhãn giọng AI và khoảng cách giữa các vùng.
 */
const SHARED_HEIGHT = 960;

/** Phần không đổi của thẻ kết quả: chữ "Đáp án", người thắng, tỉ lệ người đúng, đệm và khoảng cách. */
const RESULT_BASE_HEIGHT = 279;
const RESULT_GAP = 14;
const ANSWER_WIDTH = 912;
const ANSWER_LINE_HEIGHT = 1.14;
const ANSWER_SIZES = [76, 60, 48] as const;
const SMALLEST_ANSWER_SIZE = 40;
const EXPLANATION_WIDTH = 904;
const EXPLANATION_SIZE = 31;
const EXPLANATION_LINE_HEIGHT = 1.28;

/** Thẻ câu hỏi đã thu gọn: đệm trên dưới, câu hỏi tối đa hai dòng, ảnh nhỏ. */
const CARD_PADDING = 22 + 32;
const CARD_GAP = 16;
const MAX_PROMPT_SIZE = 46;
const MAX_PROMPT_LINES = 2;
const PROMPT_LINE_HEIGHT = 1.22;
const IMAGE_HEIGHT = 150;
/** Ô nhỏ hơn mức này thì chữ trong ô không còn đọc được trên điện thoại. */
const MIN_CELL_SIZE = 32;

/** Đáp án công bố: chữ lớn nhất mà vẫn gọn trong hai dòng. */
export function answerFontSize(answer: string): number {
  return ANSWER_SIZES.find((size) => estimateLines(answer, size, ANSWER_WIDTH) <= 2) ?? SMALLEST_ANSWER_SIZE;
}

function resultHeight({ answer, explanation }: RoundResult): number {
  const answerSize = answerFontSize(answer);
  const answerHeight = estimateLines(answer, answerSize, ANSWER_WIDTH) * answerSize * ANSWER_LINE_HEIGHT;
  if (explanation === undefined) return RESULT_BASE_HEIGHT + answerHeight;
  const explanationLines = estimateLines(explanation, EXPLANATION_SIZE, EXPLANATION_WIDTH);
  return RESULT_BASE_HEIGHT + answerHeight + RESULT_GAP + explanationLines * EXPLANATION_SIZE * EXPLANATION_LINE_HEIGHT;
}

function questionHeightWithoutPattern(question: QuestionView, askedPromptSize: number): number {
  const promptSize = Math.min(askedPromptSize, MAX_PROMPT_SIZE);
  const promptLines = Math.min(estimateLines(question.prompt, promptSize, QUESTION_TEXT_WIDTH), MAX_PROMPT_LINES);
  const imageHeight = question.image_asset_id === undefined ? 0 : IMAGE_HEIGHT + CARD_GAP;
  return CARD_PADDING + promptLines * promptSize * PROMPT_LINE_HEIGHT + imageHeight;
}

/**
 * Ô chữ lật đáp án: giữ nguyên cỡ lúc hỏi nếu đủ chỗ, chật thì nhỏ lại. Nhỏ tới mức không đọc được
 * thì bỏ (null), vì thẻ kết quả ngay bên dưới đã ghi đủ đáp án.
 */
export function fitRevealedPattern(question: QuestionView, result: RoundResult, asked: QuestionFit): PatternFit | null {
  if (question.display_pattern === undefined || asked.pattern === null) return null;
  return fitPattern(patternWords(question.display_pattern), {
    width: QUESTION_TEXT_WIDTH,
    height: SHARED_HEIGHT - resultHeight(result) - questionHeightWithoutPattern(question, asked.promptSize) - CARD_GAP,
    minCellSize: MIN_CELL_SIZE,
    maxCellSize: asked.pattern.cellSize,
  });
}
