<?php

declare(strict_types=1);

namespace App\Support;

/** So sánh MAJOR.MINOR.PATCH theo số (không theo chuỗi). Input đã qua schema `semantic_version`. */
final class SemanticVersion
{
    public static function compare(string $left, string $right): int
    {
        $leftParts = array_map('intval', explode('.', $left));
        $rightParts = array_map('intval', explode('.', $right));
        for ($index = 0; $index < 3; $index++) {
            $difference = ($leftParts[$index] ?? 0) <=> ($rightParts[$index] ?? 0);
            if ($difference !== 0) {
                return $difference;
            }
        }

        return 0;
    }
}
