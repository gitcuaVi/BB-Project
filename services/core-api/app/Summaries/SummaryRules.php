<?php

declare(strict_types=1);

namespace App\Summaries;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\PublishedVersion;
use DateTimeImmutable;

/**
 * Ràng buộc chéo của session-summary mà JSON Schema không diễn đạt được. Vi phạm là
 * summary_inconsistent (422) với message cố định chỉ rõ quy tắc, không lặp lại dữ liệu gửi lên.
 */
final class SummaryRules
{
    /** @param  array<string, mixed>  $summary  body đã qua schema */
    public function check(array $summary): void
    {
        self::ensure(new DateTimeImmutable($summary['ended_at']) >= new DateTimeImmutable($summary['started_at']), 'ended_at is before started_at');
        self::checkRounds($summary['rounds']);
        self::ensure(array_sum(array_column($summary['rounds'], 'answers_count')) === $summary['total_answers_count'], 'total_answers_count differs from the sum of rounds');
        self::ensure(array_sum(array_column($summary['rounds'], 'correct_answers_count')) === $summary['total_correct_answers_count'], 'total_correct_answers_count differs from the sum of rounds');
        self::ensure($summary['total_answers_count'] === 0 || $summary['participants_count'] >= 1, 'answers exist but participants_count is 0');
        self::checkPinnedPackage($summary);
    }

    /** @param  list<array<string, mixed>>  $rounds */
    private static function checkRounds(array $rounds): void
    {
        self::ensure($rounds === [] || array_column($rounds, 'round_number') === range(1, count($rounds)), 'round_number must run 1..n in order');
        foreach ($rounds as $round) {
            self::ensure($round['correct_answers_count'] <= $round['answers_count'], 'correct_answers_count exceeds answers_count in a round');
            if ($round['round_outcome'] === 'scored') {
                self::ensure($round['has_winner'] === ($round['correct_answers_count'] > 0), 'has_winner must be true exactly when a scored round has a correct answer');
            }
        }
    }

    /**
     * Phiên pin đúng một version đã publish; game_pack_id/version phải là của version đó.
     *
     * @param  array<string, mixed>  $summary
     */
    private static function checkPinnedPackage(array $summary): void
    {
        $version = PublishedVersion::query()->find($summary['package_id']);
        self::ensure(
            $version instanceof PublishedVersion && $version->game_pack_id === $summary['game_pack_id'] && $version->game_pack_version === $summary['game_pack_version'],
            'package_id is not the published version of game_pack_id/game_pack_version',
        );
    }

    private static function ensure(bool $condition, string $rule): void
    {
        if (! $condition) {
            throw new CloudApiException(CloudErrorCode::SummaryInconsistent, $rule);
        }
    }
}
