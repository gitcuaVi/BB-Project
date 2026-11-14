<?php

declare(strict_types=1);

namespace Tests\Feature\Summaries;

use Illuminate\Testing\TestResponse;
use Symfony\Component\HttpFoundation\Response as HttpResponse;
use Tests\Feature\Sync\StudioSyncTestCase;

abstract class SessionSummaryTestCase extends StudioSyncTestCase
{
    /** @var array<string, mixed> version đã publish mà các phiên pin */
    protected array $pinned;

    protected function setUp(): void
    {
        parent::setUp();
        $this->pinned = $this->publishNew($this->publishablePack());
    }

    /**
     * Summary hợp lệ của một phiên hai vòng, pin version đã publish.
     *
     * @param  array<string, mixed>  $overrides
     * @return array<string, mixed>
     */
    protected function summary(array $overrides = []): array
    {
        return [...[
            'schema_version' => 1,
            'session_id' => 'session-0001',
            'device_id' => $this->deviceId,
            'studio_version' => '1.2.0',
            'game_pack_id' => $this->pinned['game_pack_id'],
            'game_pack_version' => $this->pinned['game_pack_version'],
            'package_id' => $this->pinned['package_id'],
            'final_session_state' => 'completed',
            'started_at' => '2026-11-14T12:00:00.000Z',
            'ended_at' => '2026-11-14T12:45:00.000Z',
            'platforms' => ['youtube'],
            'participants_count' => 132,
            'total_answers_count' => 412,
            'total_correct_answers_count' => 97,
            'rounds' => [
                ['round_number' => 1, 'question_id' => 'q-1', 'round_outcome' => 'scored', 'answers_count' => 210, 'correct_answers_count' => 61, 'has_winner' => true, 'first_correct_answer_ms' => 1840],
                ['round_number' => 2, 'question_id' => 'q-2', 'round_outcome' => 'scored', 'answers_count' => 202, 'correct_answers_count' => 36, 'has_winner' => true, 'first_correct_answer_ms' => 2310],
            ],
        ], ...$overrides];
    }

    /**
     * @param  array<string, mixed>  $summary
     * @return TestResponse<HttpResponse>
     */
    protected function upload(array $summary): TestResponse
    {
        return $this->flushHeaders()->withToken($this->deviceToken)->postJson('/v1/session-summaries', $summary);
    }

    /** @return TestResponse<HttpResponse> */
    protected function report(string $query = ''): TestResponse
    {
        return $this->flushHeaders()->withToken($this->adminToken)->getJson('/v1/reports/sessions'.($query === '' ? '' : "?{$query}"));
    }
}
