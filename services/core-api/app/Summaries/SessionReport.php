<?php

declare(strict_types=1);

namespace App\Summaries;

use App\Models\SessionSummary;
use App\Support\UtcTime;
use DateTimeInterface;
use Illuminate\Support\Facades\DB;

/** Báo cáo session-report-response.v1: tổng và theo game pack, tính bằng SQL aggregate. */
final class SessionReport
{
    public function __construct(private readonly int $retentionDays) {}

    /** @return array<string, mixed> */
    public function build(DateTimeInterface $from, DateTimeInterface $to, ?string $gamePackId): array
    {
        $query = SessionSummary::query()
            ->where('started_at', '>=', $from)->where('started_at', '<', $to)
            ->when($gamePackId !== null, fn ($builder) => $builder->where('game_pack_id', $gamePackId))
            ->groupBy('game_pack_id')
            ->select('game_pack_id')
            ->selectRaw('COUNT(*) AS sessions_count')
            ->selectRaw("SUM(CASE WHEN final_session_state = 'completed' THEN 1 ELSE 0 END) AS completed_sessions_count")
            ->selectRaw('SUM(rounds_count) AS rounds_count, SUM(scored_rounds_count) AS scored_rounds_count')
            ->selectRaw('SUM(participants_count) AS participants_count, SUM(answers_count) AS answers_count, SUM(correct_answers_count) AS correct_answers_count')
            ->orderByDesc(DB::raw('COUNT(*)'))->orderBy('game_pack_id')
            ->limit(1000);

        $packs = [];
        $totals = self::emptyCounts();
        foreach ($query->toBase()->get() as $row) {
            $counts = self::counts((array) $row);
            foreach ($counts as $field => $value) {
                $totals[$field] += $value;
            }
            $packs[] = ['game_pack_id' => (string) $row->game_pack_id, 'aggregate' => self::aggregate($counts)];
        }

        return [
            'schema_version' => 1,
            'from' => UtcTime::format($from),
            'to' => UtcTime::format($to),
            'retention_days' => $this->retentionDays,
            'totals' => self::aggregate($totals),
            'game_packs' => $packs,
        ];
    }

    /**
     * @param  array<string, mixed>  $row
     * @return array<string, int>
     */
    private static function counts(array $row): array
    {
        $counts = self::emptyCounts();
        foreach (array_keys($counts) as $field) {
            $counts[$field] = (int) ($row[$field] ?? 0);
        }
        $counts['aborted_sessions_count'] = $counts['sessions_count'] - $counts['completed_sessions_count'];

        return $counts;
    }

    /** @return array<string, int> */
    private static function emptyCounts(): array
    {
        return array_fill_keys(['sessions_count', 'completed_sessions_count', 'aborted_sessions_count', 'rounds_count', 'scored_rounds_count', 'participants_count', 'answers_count', 'correct_answers_count'], 0);
    }

    /**
     * @param  array<string, int>  $counts
     * @return array<string, int>
     */
    private static function aggregate(array $counts): array
    {
        if ($counts['answers_count'] === 0) {
            return $counts;
        }

        return [...$counts, 'correct_rate_permille' => intdiv($counts['correct_answers_count'] * 1000, $counts['answers_count'])];
    }
}
