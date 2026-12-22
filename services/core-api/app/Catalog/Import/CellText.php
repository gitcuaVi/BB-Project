<?php

declare(strict_types=1);

namespace App\Catalog\Import;

use Normalizer;

/** Chuẩn hóa chữ lấy từ ô bảng tính. */
final class CellText
{
    /** NFC, bỏ khoảng trắng hai đầu, gộp khoảng trắng giữa (kể cả xuống dòng và khoảng trắng cứng). */
    public static function clean(string $text): string
    {
        $normalized = Normalizer::normalize($text, Normalizer::FORM_C);

        return trim((string) preg_replace('/\s+/u', ' ', $normalized === false ? $text : $normalized));
    }

    /** Khóa so sánh không phân biệt hoa thường. */
    public static function key(string $text): string
    {
        return mb_strtolower(self::clean($text));
    }
}
