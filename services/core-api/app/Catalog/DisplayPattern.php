<?php

declare(strict_types=1);

namespace App\Catalog;

use Normalizer;

/**
 * Gợi ý ô chữ (ví dụ `L_G____` cho `LIGHTER`) phải khớp đáp án theo từng grapheme:
 * - cùng số grapheme;
 * - dấu cách đúng vị trí dấu cách của đáp án;
 * - mỗi ô khác dấu cách là `_` (ô trống) hoặc đúng ký tự của đáp án (không phân biệt hoa thường);
 * - có ít nhất một `_`, để gợi ý không lộ toàn bộ đáp án.
 */
final class DisplayPattern
{
    /** Lý do không hợp lệ, hoặc null nếu khớp. */
    public static function mismatch(string $answer, string $pattern): ?string
    {
        $answerCells = self::graphemes($answer);
        $patternCells = self::graphemes($pattern);
        if (count($answerCells) !== count($patternCells)) {
            return 'display_pattern must have one cell per answer character';
        }
        $hasBlank = false;
        foreach ($answerCells as $index => $answerCell) {
            $patternCell = $patternCells[$index];
            if ($answerCell === ' ' || $patternCell === ' ') {
                if ($answerCell !== $patternCell) {
                    return 'display_pattern spaces must match the answer';
                }

                continue;
            }
            if ($patternCell === '_') {
                $hasBlank = true;

                continue;
            }
            if (mb_strtoupper($patternCell) !== mb_strtoupper($answerCell)) {
                return 'display_pattern reveals a character that is not in the answer';
            }
        }

        return $hasBlank ? null : 'display_pattern must hide at least one character';
    }

    /** @return list<string> */
    private static function graphemes(string $text): array
    {
        $normalized = Normalizer::normalize($text, Normalizer::FORM_C);
        $cells = preg_split('/(\X)/u', $normalized === false ? $text : $normalized, -1, PREG_SPLIT_NO_EMPTY | PREG_SPLIT_DELIM_CAPTURE);

        return $cells === false ? [] : $cells;
    }
}
