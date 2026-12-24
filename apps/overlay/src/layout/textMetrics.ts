/**
 * Ước lượng số dòng của một đoạn chữ Baloo 2 mà không cần DOM, để chọn cỡ chữ trước khi vẽ. Bề rộng
 * lấy theo số đo của weight 800 (rộng nhất) và làm tròn lên, nên số dòng thật không nhiều hơn.
 */
import { graphemes } from "../text/graphemes.ts";

/** Bề rộng theo em. Dấu thanh không làm chữ rộng ra; riêng móc của ơ và ư thì có. */
const SPACE_WIDTH = 0.2;
const HORN = "\u031B";
const HORN_WIDTH = 0.15;
const LETTER_WIDTHS: ReadonlyMap<string, number> = new Map(([
  [".,'’·", 0.25],
  ["ijlI:;!()/|", 0.35],
  ["t1-frJ\"", 0.45],
  ["csz7?", 0.5],
  ["aevxEFL235–+=_", 0.55],
  ["bdghknopquyđCPSTYZ689", 0.6],
  ["ABKRVX04", 0.65],
  ["DGHNUĐ&", 0.7],
  ["OQ…#wM%", 0.8],
  ["mW", 0.9],
] as const).flatMap(([letters, width]) => Array.from(letters, (letter): [string, number] => [letter, width])));
const OTHER_LATIN_WIDTH = 0.8;
const LATIN = /^[ -\u024F\u2000-\u206F]/u;
/** Chữ Hán, tiếng Thái, emoji… dùng font hệ thống; emoji rộng nhất. */
const NON_LATIN_WIDTH = 1.3;

function glyphWidth(grapheme: string): number {
  const decomposed = grapheme.normalize("NFD");
  if (!LATIN.test(decomposed)) return NON_LATIN_WIDTH;
  const letterWidth = LETTER_WIDTHS.get(decomposed.charAt(0)) ?? OTHER_LATIN_WIDTH;
  return decomposed.includes(HORN) ? letterWidth + HORN_WIDTH : letterWidth;
}

/** Số dòng khi xuống dòng ở khoảng trắng; từ dài hơn một dòng được ngắt giữa chừng như CSS. */
export function estimateLines(text: string, fontSize: number, width: number): number {
  const lineWidth = width / fontSize;
  let lines = 1;
  let used = 0;
  for (const word of text.split(/\s+/u).filter((part) => part.length > 0)) {
    const wordWidth = graphemes(word).reduce((sum, grapheme) => sum + glyphWidth(grapheme), 0);
    const joined = used === 0 ? wordWidth : used + SPACE_WIDTH + wordWidth;
    if (joined <= lineWidth) {
      used = joined;
      continue;
    }
    lines += (used === 0 ? 0 : 1) + Math.ceil(wordWidth / lineWidth) - 1;
    used = wordWidth % lineWidth;
  }
  return lines;
}
