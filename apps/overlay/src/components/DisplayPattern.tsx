const segmenter = new Intl.Segmenter("vi", { granularity: "grapheme" });

/** Tách theo grapheme để chữ có dấu tổ hợp vẫn là một ô. */
export function patternCells(pattern: string): string[] {
  return Array.from(segmenter.segment(pattern), (segment) => segment.segment);
}

/** Gợi ý ô chữ, ví dụ `L_G____`: `_` là ô trống, dấu cách là khoảng ngăn giữa các từ. */
export function DisplayPattern({ pattern }: { readonly pattern: string }) {
  const cells = patternCells(pattern);
  return (
    <div className="pattern" role="img" aria-label={`Gợi ý ${cells.length} ký tự`}>
      {cells.map((cell, index) =>
        cell === " " ? (
          <span key={index} className="pattern__gap" />
        ) : (
          <span key={index} className={cell === "_" ? "pattern__cell pattern__cell--blank" : "pattern__cell"}>
            {cell === "_" ? "" : cell}
          </span>
        ),
      )}
    </div>
  );
}
