<?php

declare(strict_types=1);

namespace Tests\Unit\Publishing;

use App\Publishing\CanonicalJson;
use InvalidArgumentException;
use PHPUnit\Framework\TestCase;
use stdClass;

final class CanonicalJsonTest extends TestCase
{
    public function test_sorts_object_keys_and_drops_whitespace(): void
    {
        $this->assertSame('{"a":[1,true,null],"b":{"c":"x","d":-2}}', CanonicalJson::encode(['b' => ['d' => -2, 'c' => 'x'], 'a' => [1, true, null]]));
    }

    public function test_keys_sort_by_utf16_code_units_not_bytes(): void
    {
        // U+E000 đứng sau U+1F600 theo byte UTF-8 nhưng trước theo UTF-16 (surrogate D83D).
        $this->assertSame("{\"\u{1F600}\":2,\"\u{E000}\":1}", CanonicalJson::encode(["\u{E000}" => 1, "\u{1F600}" => 2]));
    }

    public function test_strings_escape_like_ecmascript(): void
    {
        // Không escape '/', chữ có dấu hay U+2028 (giống JSON.stringify); control char viết \u00xx thường.
        $expected = '"Bật lửa / \"x\" \\\\ \n\t\u001f '."\u{2028}".'"';
        $this->assertSame($expected, CanonicalJson::encode("Bật lửa / \"x\" \\ \n\t\x1f \u{2028}"));
    }

    public function test_empty_std_class_is_an_object_and_empty_list_an_array(): void
    {
        $this->assertSame('{"a":{},"b":[]}', CanonicalJson::encode(['b' => [], 'a' => new stdClass]));
    }

    public function test_floats_are_rejected(): void
    {
        $this->expectException(InvalidArgumentException::class);
        CanonicalJson::encode(['score' => 1.5]);
    }

    public function test_invalid_utf8_is_rejected(): void
    {
        $this->expectException(InvalidArgumentException::class);
        CanonicalJson::encode("\xC3\x28");
    }
}
