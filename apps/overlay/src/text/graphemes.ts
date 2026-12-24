const segmenter = new Intl.Segmenter("vi", { granularity: "grapheme" });

/** Tách theo ký tự người xem nhìn thấy: chữ có dấu tổ hợp vẫn là một phần tử. */
export function graphemes(text: string): string[] {
  return Array.from(segmenter.segment(text), (segment) => segment.segment);
}
