<?php

declare(strict_types=1);

namespace App\Publishing;

use InvalidArgumentException;
use JsonException;
use stdClass;

/**
 * RFC 8785 (JCS) cho tập con JSON mà contract dùng: object, array, string, boolean, null và số
 * nguyên. Số thực bị từ chối để PHP/Rust/TypeScript không lệch format số (giống
 * contracts/tests/canonical-json.ts). Mảng PHP list là JSON array, mảng có key là object;
 * stdClass luôn là object.
 */
final class CanonicalJson
{
    private const STRING_FLAGS = JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS | JSON_THROW_ON_ERROR;

    public static function encode(mixed $value): string
    {
        return match (true) {
            $value === null => 'null',
            is_bool($value) => $value ? 'true' : 'false',
            is_int($value) => (string) $value,
            is_string($value) => self::string($value),
            $value instanceof stdClass => self::object(get_object_vars($value)),
            is_array($value) && array_is_list($value) => '['.implode(',', array_map(self::encode(...), $value)).']',
            is_array($value) => self::object($value),
            default => throw new InvalidArgumentException('Canonical JSON supports only objects, arrays, strings, booleans, null and integers, got '.get_debug_type($value)),
        };
    }

    /** @param  array<int|string, mixed>  $members */
    private static function object(array $members): string
    {
        $keys = array_map('strval', array_keys($members));
        usort($keys, self::compareUtf16(...));
        $encoded = array_map(fn (string $key) => self::string($key).':'.self::encode($members[$key]), $keys);

        return '{'.implode(',', $encoded).'}';
    }

    private static function string(string $value): string
    {
        try {
            return json_encode($value, self::STRING_FLAGS);
        } catch (JsonException $exception) {
            throw new InvalidArgumentException('Canonical JSON strings must be valid UTF-8', previous: $exception);
        }
    }

    /** JCS sắp key theo UTF-16 code unit; so byte của UTF-16BE cho đúng thứ tự đó. */
    private static function compareUtf16(string $left, string $right): int
    {
        return strcmp((string) mb_convert_encoding($left, 'UTF-16BE', 'UTF-8'), (string) mb_convert_encoding($right, 'UTF-16BE', 'UTF-8'));
    }
}
