<?php

declare(strict_types=1);

namespace Tests\Unit\Publishing;

use App\Publishing\SemanticVersion;
use App\Publishing\VersionBump;
use InvalidArgumentException;
use PHPUnit\Framework\TestCase;

final class VersionBumpTest extends TestCase
{
    /**
     * @param  array<string, mixed>  $overrides
     * @return array<string, mixed>
     */
    private static function question(string $id, array $overrides = []): array
    {
        return [...['question_id' => $id, 'question_type' => 'multiple_choice', 'prompt' => 'Cái ghế?', 'answer' => 'B', 'choices' => [['choice_key' => 'A', 'label' => 'TABLE'], ['choice_key' => 'B', 'label' => 'CHAIR']], 'duration_ms' => 8000, 'base_score' => 80, 'difficulty' => 'easy', 'is_enabled' => true], ...$overrides];
    }

    public function test_identical_content_needs_no_new_version(): void
    {
        $this->assertNull(VersionBump::between([self::question('q1')], [self::question('q1')], false));
    }

    public function test_key_order_does_not_count_as_a_change(): void
    {
        $reordered = array_reverse(self::question('q1'), true);
        $reordered['choices'] = [['label' => 'TABLE', 'choice_key' => 'A'], ['label' => 'CHAIR', 'choice_key' => 'B']];
        $this->assertNull(VersionBump::between([self::question('q1')], [$reordered], false));
    }

    public function test_removing_or_changing_how_a_question_is_scored_is_major(): void
    {
        $before = [self::question('q1'), self::question('q2')];
        $this->assertSame(VersionBump::Major, VersionBump::between($before, [self::question('q1')], false));
        $this->assertSame(VersionBump::Major, VersionBump::between($before, [self::question('q1'), self::question('q2', ['answer' => 'A'])], false));
        $this->assertSame(VersionBump::Major, VersionBump::between($before, [self::question('q1'), self::question('q2', ['choices' => [['choice_key' => 'A', 'label' => 'SOFA'], ['choice_key' => 'B', 'label' => 'CHAIR']]])], false));
        // Xóa một câu và thêm câu khác vẫn là major.
        $this->assertSame(VersionBump::Major, VersionBump::between($before, [self::question('q1'), self::question('q3')], false));
    }

    public function test_only_adding_questions_is_minor(): void
    {
        $this->assertSame(VersionBump::Minor, VersionBump::between([self::question('q1')], [self::question('q1'), self::question('q2')], false));
    }

    public function test_text_order_timing_and_other_changes_are_patch(): void
    {
        $before = [self::question('q1'), self::question('q2')];
        $this->assertSame(VersionBump::Patch, VersionBump::between($before, [self::question('q1', ['prompt' => 'Ghế?']), self::question('q2')], false));
        $this->assertSame(VersionBump::Patch, VersionBump::between($before, array_reverse($before), false));
        $this->assertSame(VersionBump::Patch, VersionBump::between($before, [self::question('q1', ['duration_ms' => 9000, 'is_enabled' => false]), self::question('q2')], false));
        $this->assertSame(VersionBump::Patch, VersionBump::between($before, $before, true));
    }

    public function test_semantic_versions_bump_and_compare(): void
    {
        $version = SemanticVersion::parse('1.4.2');
        $this->assertSame(['2.0.0', '1.5.0', '1.4.3', '1.0.0'], array_map(fn (VersionBump $bump) => (string) $version->bump($bump), [VersionBump::Major, VersionBump::Minor, VersionBump::Patch, VersionBump::Initial]));
        $this->assertSame(1, SemanticVersion::parse('1.10.0')->compare(SemanticVersion::parse('1.9.9')));
        $this->assertFalse(SemanticVersion::isValid('01.0.0'));
        $this->expectException(InvalidArgumentException::class);
        SemanticVersion::parse('1.0.0-beta');
    }
}
