import { describe, expect, it } from "vitest";
import type { QuestionView } from "../src/contract/types.ts";
import { patternCellSize, patternRows, patternWords, revealPattern } from "../src/layout/patternFit.ts";
import { QUESTION_TEXT_WIDTH, answerFontSize, fitQuestion } from "../src/layout/questionFit.ts";
import { estimateLines } from "../src/layout/textMetrics.ts";
import { graphemes } from "../src/text/graphemes.ts";

const LONGEST_PROMPT = "Thành phố nào sau đây là thủ đô của nước Úc hiện nay? ".repeat(6).slice(0, 300);
const LONGEST_LABEL = "một nhãn dài hết mức contract cho phép ".repeat(4).slice(0, 120);
const KEYS = ["A", "B", "C", "D"] as const;

function choicesQuestion(prompt: string, labels: readonly string[]): QuestionView {
  const [first, second, ...rest] = labels.map((label, index) => ({ choice_key: KEYS[index] ?? "A", label }));
  if (first === undefined || second === undefined) throw new Error("two labels expected");
  return { question_id: "q-1", question_type: "multiple_choice", prompt, choices: [first, second, ...rest] as NonNullable<QuestionView["choices"]> };
}

function wordQuestion(prompt: string, change: Partial<QuestionView> = {}): QuestionView {
  return { question_id: "q-1", question_type: "exact_word", prompt, ...change } as QuestionView;
}

describe("line estimate", () => {
  it("wraps at words and never splits a short word", () => {
    expect(estimateLines("Sydney", 44, 320)).toBe(1);
    expect(estimateLines("Sydney Melbourne", 44, 320)).toBe(2);
  });

  it("breaks a word that is longer than the line", () => {
    expect(estimateLines("W".repeat(40), 40, 400)).toBeGreaterThanOrEqual(3);
  });

  it("measures letters as viewers see them, not combining marks", () => {
    const composed = "Đồ vật trong nhà bếp của bà ngoại";
    expect(estimateLines(composed.normalize("NFD"), 60, 500)).toBe(estimateLines(composed, 60, 500));
  });
});

describe("question text size", () => {
  it("makes a short question the largest thing on screen", () => {
    expect(fitQuestion(wordQuestion("Thủ đô của Úc?")).promptSize).toBe(100);
  });

  it("never grows when the question gets longer", () => {
    const sizes = [10, 30, 60, 120, 200, 300].map((length) => fitQuestion(wordQuestion(LONGEST_PROMPT.slice(0, length))).promptSize);
    expect(sizes).toEqual([...sizes].sort((left, right) => right - left));
    expect(sizes.at(-1)).toBeLessThan(sizes[0] ?? 0);
  });

  it("gives up text size so the picture stays recognisable", () => {
    const prompt = LONGEST_PROMPT.slice(0, 200);
    const plain = fitQuestion(wordQuestion(prompt, { topic: "Đồ vật", display_pattern: "L_G____" }));
    const pictured = fitQuestion(wordQuestion(prompt, { topic: "Đồ vật", display_pattern: "L_G____", image_asset_id: "asset-1" }));
    expect(pictured.promptSize).toBeLessThan(plain.promptSize);
  });
});

describe("choice layout", () => {
  it("uses two columns only when every label fits on one line there", () => {
    expect(fitQuestion(choicesQuestion("Thủ đô của Úc?", ["Sydney", "Canberra", "Melbourne", "Perth"])).choiceColumns).toBe(2);
    expect(fitQuestion(choicesQuestion("Thủ đô của Úc?", ["Sydney", "Lãnh thổ Thủ đô Úc", "Melbourne", "Perth"])).choiceColumns).toBe(1);
  });

  it("shrinks labels only as far as needed", () => {
    const typical = fitQuestion(choicesQuestion("Thủ đô của Úc?", ["Sydney", "Lãnh thổ Thủ đô Úc"]));
    const longest = fitQuestion(choicesQuestion(LONGEST_PROMPT, KEYS.map(() => LONGEST_LABEL)));
    expect(typical.labelSize).toBe(44);
    expect(longest.labelSize).toBeGreaterThanOrEqual(26);
    expect(longest.labelSize).toBeLessThan(typical.labelSize);
  });
});

describe("announced answer size", () => {
  it("steps down for long answers", () => {
    expect(answerFontSize("LIGHTER")).toBe(76);
    expect(answerFontSize(`B · ${LONGEST_LABEL}`)).toBeLessThan(answerFontSize("B · Canberra, thuộc Lãnh thổ Thủ đô Úc"));
  });
});

describe("letter tiles", () => {
  it("splits a pattern into words of visible letters", () => {
    expect(patternWords("I__ C____")).toEqual([["I", "_", "_"], ["C", "_", "_", "_", "_"]]);
    expect(patternWords("L_G____").flat()).toHaveLength(7);
    expect(graphemes("bật".normalize("NFD"))).toHaveLength(3);
  });

  it("keeps a short word at full size on one row", () => {
    const words = patternWords("L_G____");
    expect(patternCellSize(words, QUESTION_TEXT_WIDTH, 96)).toBe(96);
    expect(patternRows(words, 96, QUESTION_TEXT_WIDTH)).toBe(1);
  });

  it.each([
    ["one long word", "_".repeat(28)],
    ["the longest phrase the contract allows", "____ ".repeat(13).slice(0, 64)],
    ["the longest word the contract allows", "_".repeat(64)],
  ])("shrinks tiles so %s stays inside the card", (_name, pattern) => {
    const words = patternWords(pattern);
    const size = patternCellSize(words, QUESTION_TEXT_WIDTH, 96);
    expect(size).toBeGreaterThanOrEqual(24);
    expect(patternRows(words, size, QUESTION_TEXT_WIDTH)).toBeLessThanOrEqual(3);
  });
});

describe("answer reveal", () => {
  it("fills the blanks and keeps the given letters apart from them", () => {
    const cells = revealPattern(patternWords("L_G____"), "LIGHTER").flat();
    expect(cells.map((cell) => cell.letter).join("")).toBe("LIGHTER");
    expect(cells.map((cell) => cell.kind)).toEqual(["given", "revealed", "given", "revealed", "revealed", "revealed", "revealed"]);
  });

  it("reveals phrases word by word and ignores letter case", () => {
    const cells = revealPattern(patternWords("I__ C____"), "ice cream");
    expect(cells.map((word) => word.map((cell) => cell.letter).join(""))).toEqual(["Ice", "Cream"]);
  });

  it.each([
    ["the answer has another length", "LIGHT"],
    ["a given letter does not match", "MIGHTER"],
    ["the words break elsewhere", "LIG TER"],
    ["there is no answer yet", null],
  ])("keeps the blanks when %s", (_name, answer) => {
    const cells = revealPattern(patternWords("L_G____"), answer).flat();
    expect(cells.map((cell) => cell.kind)).toEqual(["given", "blank", "given", "blank", "blank", "blank", "blank"]);
    expect(cells.map((cell) => cell.letter).join("")).toBe("LG");
  });
});
