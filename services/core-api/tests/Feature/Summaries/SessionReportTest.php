<?php

declare(strict_types=1);

namespace Tests\Feature\Summaries;

use App\Identity\Role;
use App\Models\SessionSummary;
use App\Models\SessionSummaryReceipt;
use Carbon\CarbonImmutable;
use Illuminate\Support\Facades\Artisan;

final class SessionReportTest extends SessionSummaryTestCase
{
    private const RANGE = 'from=2026-11-01T00:00:00Z&to=2026-11-15T00:00:00Z';

    public function test_report_aggregates_totals_and_game_packs(): void
    {
        $this->upload($this->summary())->assertCreated();
        $this->upload($this->summary(['session_id' => 's2', 'final_session_state' => 'aborted', 'participants_count' => 10, 'total_answers_count' => 210, 'total_correct_answers_count' => 61, 'rounds' => [$this->summary()['rounds'][0]]]))->assertCreated();
        $other = $this->publishNew($this->publishablePack());
        $this->upload($this->summary(['session_id' => 's3', 'game_pack_id' => $other['game_pack_id'], 'package_id' => $other['package_id']]))->assertCreated();
        // Ngoài khoảng thời gian.
        $this->upload($this->summary(['session_id' => 'old', 'started_at' => '2026-09-01T12:00:00.000Z', 'ended_at' => '2026-09-01T13:00:00.000Z']))->assertCreated();

        $report = $this->report(self::RANGE);
        $report->assertOk();
        $this->assertContract($report, 'session-report-response');
        $this->assertSame([
            'sessions_count' => 3, 'completed_sessions_count' => 2, 'aborted_sessions_count' => 1, 'rounds_count' => 5, 'scored_rounds_count' => 5,
            'participants_count' => 274, 'answers_count' => 1034, 'correct_answers_count' => 255, 'correct_rate_permille' => 246,
        ], $report->json('totals'));
        $this->assertSame([$this->pinned['game_pack_id'], $other['game_pack_id']], array_column($report->json('game_packs'), 'game_pack_id'));
        $this->assertSame(2, $report->json('game_packs.0.aggregate.sessions_count'));

        $filtered = $this->report(self::RANGE.'&game_pack_id='.$other['game_pack_id']);
        $this->assertContract($filtered, 'session-report-response');
        $this->assertSame([1, 365], [$filtered->json('totals.sessions_count'), $filtered->json('retention_days')]);
    }

    public function test_empty_report_has_no_rate(): void
    {
        $report = $this->report(self::RANGE);
        $this->assertContract($report, 'session-report-response');
        $this->assertArrayNotHasKey('correct_rate_permille', $report->json('totals'));
        $this->assertSame([], $report->json('game_packs'));
    }

    public function test_report_requires_reports_scope_and_a_valid_range(): void
    {
        $this->assertCloudError($this->flushHeaders()->withToken($this->editorToken)->getJson('/v1/reports/sessions'), 403, 'insufficient_scope');
        $streamer = $this->loginAs($this->user(Role::Streamer));
        $this->assertCloudError($this->flushHeaders()->withToken($streamer)->getJson('/v1/reports/sessions'), 403, 'insufficient_scope');
        $this->assertCloudError($this->report('from=2026-11-15T00:00:00Z&to=2026-11-01T00:00:00Z'), 400, 'invalid_request');
        $this->assertCloudError($this->report('from=2024-01-01T00:00:00Z&to=2026-01-01T00:00:00Z'), 400, 'invalid_request');
        $this->assertCloudError($this->report('from=yesterday'), 400, 'invalid_request');
        $this->assertContract($this->report(), 'session-report-response');
    }

    public function test_retention_removes_old_numbers_but_retries_stay_duplicates(): void
    {
        $now = CarbonImmutable::now('UTC');
        $recent = $this->summary(['session_id' => 'recent', 'started_at' => $now->subDays(3)->format('Y-m-d\TH:i:s.v\Z'), 'ended_at' => $now->subDays(3)->addHour()->format('Y-m-d\TH:i:s.v\Z')]);
        $old = $this->summary(['session_id' => 'old', 'started_at' => $now->subDays(400)->format('Y-m-d\TH:i:s.v\Z'), 'ended_at' => $now->subDays(400)->addHour()->format('Y-m-d\TH:i:s.v\Z')]);
        $this->upload($recent)->assertCreated();
        $this->upload($old)->assertCreated();

        $this->assertSame(0, Artisan::call('core:prune-session-summaries'));
        $this->assertSame(['recent'], SessionSummary::query()->pluck('session_id')->all());
        $this->assertSame(0, Artisan::call('core:prune-session-summaries'));

        // Studio retry muộn bản đã bị xóa: vẫn duplicate, không tạo lại số liệu.
        $this->upload($old)->assertOk()->assertJsonPath('outcome', 'duplicate');
        $this->assertSame(2, SessionSummaryReceipt::query()->count());
        $this->assertSame(1, SessionSummary::query()->count());
    }

    public function test_prune_refuses_an_invalid_retention(): void
    {
        config(['core.summaries.retention_days' => 0]);
        $this->assertNotSame(0, Artisan::call('core:prune-session-summaries'));
    }
}
