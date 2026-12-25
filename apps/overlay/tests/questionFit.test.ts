import { describe, expect, it } from "vitest";
import type { QuestionView, RoundResult } from "../src/contract/types.ts";
import { patternWords, revealPattern } from "../src/layout/patternFit.ts";
import { fitQuestion } from "../src/layout/questionFit.ts";
import { answerFontSize, fitRevealedPattern } from "../src/layout/resultFit.ts";
import { estimateLines } from "../src/layout/textMetrics.ts";
import { graphemes } from "../src/text/graphemes.ts";

const LONGEST_PROMPT = "Thành phố nào sau đây là thủ đô của nước Úc hiện nay? ".repeat(6).slice(0, 300);
const LONGEST_LABEL = "một nhãn dài hết mức contract cho phép ".repeat(4).slice(0, 120);
const KEYS = ["A", "B", "C", "D"] as const;
const SAYING_PROMPT = "Điền câu ca dao nói về công ơn cha mẹ";
const LONGEST_SAYING = "công cha như núi thái sơn nghĩa mẹ như nước trong nguồn chảy ra một lòng thờ mẹ kính cha cho tròn chữ hiếu".slice(0, 100);

function choicesQuestion(prompt: string, labels: readonly string[]): QuestionView {
  const [first, second, ...rest] = labels.map((label, index) => ({ choice_key: KEYS[index] ?? "A", label }));
  if (first === undefined || second === undefined) throw new Error("two labels expected");
  return { question_id: "q-1", question_type: "multiple_choice", prompt, choices: [first, second, ...rest] as NonNullable<QuestionView["choices"]> };
}

function wordQuestion(prompt: string, change: Partial<QuestionView> = {}): QuestionView {
  return { question_id: "q-1", question_type: "exact_word", prompt, ...change } as QuestionView;
}

/** Cỡ ô chữ khi gợi ý che hết đáp án. */
function tileSize(prompt: string, answer: string, change: Partial<QuestionView> = {}): number {
  const { pattern } = fitQuestion(wordQuestion(prompt, { topic: "Ca dao", display_pattern: answer.replace(/\S/gu, "_"), ...change }));
  if (pattern === null) throw new Error("letter tiles expected");
  return pattern.cellSize;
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
    const hint = LONGEST_SAYING.replace(/\S/gu, "_");
    const plain = fitQuestion(wordQuestion(LONGEST_PROMPT, { topic: "Đồ vật", display_pattern: hint }));
    const pictured = fitQuestion(wordQuestion(LONGEST_PROMPT, { topic: "Đồ vật", display_pattern: hint, image_asset_id: "asset-1" }));
    expect(pictured.promptSize).toBeLessThan(plain.promptSize);
  });

  it("gives up text size before the letter tiles become much smaller than it", () => {
    const { promptSize, pattern } = fitQuestion(wordQuestion(SAYING_PROMPT, { display_pattern: LONGEST_SAYING.replace(/\S/gu, "_"), image_asset_id: "asset-1" }));
    expect(pattern?.cellSize).toBeGreaterThanOrEqual(promptSize * 0.7);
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

describe("letter tiles with the answer", () => {
  const question = wordQuestion(SAYING_PROMPT, { display_pattern: "có công mài sắt có ngày nên kim".replace(/\S/gu, "_") });
  const asked = fitQuestion(question);
  const revealed = (explanation?: string) => {
    const counts = { correct_users_count: 0, unique_participants_count: 0, accepted_comment_count: 0 };
    const result: RoundResult = { answer: "có công mài sắt có ngày nên kim", winner: null, ...counts, ...(explanation === undefined ? {} : { explanation }) };
    return fitRevealedPattern(question, result, asked)?.cellSize ?? null;
  };

  it("stay as they were while there is room", () => {
    expect(revealed()).toBe(asked.pattern?.cellSize);
    expect(revealed("Kiên trì thì việc khó đến đâu cũng làm được.")).toBe(asked.pattern?.cellSize);
  });

  it("shrink to make room for a long explanation, but stay readable", () => {
    const size = revealed(LONGEST_PROMPT);
    expect(size).toBeLessThan(asked.pattern?.cellSize ?? 0);
    expect(size).toBeGreaterThanOrEqual(32);
  });

  it("give way entirely when they could not be read, because the result card has the answer", () => {
    const longest = wordQuestion(SAYING_PROMPT, { display_pattern: LONGEST_SAYING.replace(/\S/gu, "_"), image_asset_id: "asset-1" });
    const counts = { correct_users_count: 0, unique_participants_count: 0, accepted_comment_count: 0 };
    const result: RoundResult = { answer: LONGEST_SAYING, explanation: LONGEST_PROMPT, winner: null, ...counts };
    expect(fitRevealedPattern(longest, result, fitQuestion(longest))).toBeNull();
  });

  it("do not appear for a question without a hint", () => {
    const plain = wordQuestion(SAYING_PROMPT);
    const counts = { correct_users_count: 0, unique_participants_count: 0, accepted_comment_count: 0 };
    expect(fitRevealedPattern(plain, { answer: "LIGHTER", winner: null, ...counts }, fitQuestion(plain))).toBeNull();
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

  it("keeps a long word whole however short the question is", () => {
    expect(tileSize("Tên loài hoa này?", "chrysanthemums")).toBeLessThan(65);
    expect(tileSize("Tên loài hoa này?", "chrysanthemums")).toBeGreaterThanOrEqual(56);
  });

  it("keeps a short word at full size", () => {
    expect(tileSize("Cái bật lửa tiếng Anh là gì?", "LIGHTER")).toBe(96);
  });

  it("has no tiles without a hint", () => {
    expect(fitQuestion(wordQuestion("Cái bật lửa tiếng Anh là gì?")).pattern).toBeNull();
  });

  it.each([
    ["57 characters", "một cây làm chẳng nên non ba cây chụm lại nên hòn núi cao"],
    ["88 characters", LONGEST_SAYING.slice(0, 88)],
    ["100 characters, the most the contract allows", LONGEST_SAYING],
  ])("keeps the tiles of a saying readable on a phone: %s", (_name, saying) => {
    expect(tileSize(SAYING_PROMPT, saying)).toBeGreaterThanOrEqual(44);
    expect(tileSize(SAYING_PROMPT, saying, { image_asset_id: "asset-1" })).toBeGreaterThanOrEqual(38);
  });

  it("never grows the tiles when the hint gets longer", () => {
    const sizes = [6, 12, 25, 50, 75, 100].map((length) => tileSize(SAYING_PROMPT, LONGEST_SAYING.slice(0, length).trim()));
    expect(sizes).toEqual([...sizes].sort((left, right) => right - left));
  });

  it("still shows a hint of one hundred letters without a space", () => {
    expect(tileSize(SAYING_PROMPT, "_".repeat(100))).toBeGreaterThanOrEqual(38);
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
