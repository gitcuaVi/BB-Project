<?php

declare(strict_types=1);

namespace Tests\Feature\Summaries;

use App\Models\SessionSummary;
use App\Models\SessionSummaryReceipt;

final class SummaryUploadTest extends SessionSummaryTestCase
{
    public function test_first_upload_is_accepted_and_stores_only_aggregates(): void
    {
        $response = $this->upload($this->summary());
        $response->assertCreated();
        $this->assertContract($response, 'session-summary-receipt');
        $this->assertSame(['session-0001', 'accepted'], [$response->json('session_id'), $response->json('outcome')]);

        $stored = SessionSummary::query()->findOrFail('session-0001');
        $this->assertSame([412, 97, 2, 2, 132], [$stored->answers_count, $stored->correct_answers_count, $stored->rounds_count, $stored->scored_rounds_count, $stored->participants_count]);
    }

    public function test_retry_with_the_same_content_is_a_duplicate_and_never_doubles_the_report(): void
    {
        $first = $this->upload($this->summary());
        // Retry sau timeout: cùng nội dung, khác thứ tự key và khoảng trắng.
        $reordered = array_reverse($this->summary(), true);
        $server = ['CONTENT_TYPE' => 'application/json', 'HTTP_ACCEPT' => 'application/json', 'HTTP_AUTHORIZATION' => "Bearer {$this->deviceToken}"];
        $retry = $this->flushHeaders()->call('POST', '/v1/session-summaries', [], [], [], $server, (string) json_encode($reordered, JSON_PRETTY_PRINT));
        $retry->assertOk();
        $this->assertContract($retry, 'session-summary-receipt');
        $this->assertSame(['duplicate', $first->json('received_at')], [$retry->json('outcome'), $retry->json('received_at')]);
        $this->upload($this->summary())->assertOk();

        $this->assertSame(1, SessionSummary::query()->count());
        $this->assertSame(1, $this->report('from=2026-11-01T00:00:00Z&to=2026-11-15T00:00:00Z')->json('totals.sessions_count'));
    }

    public function test_same_session_with_different_content_is_a_conflict_and_keeps_the_first(): void
    {
        $this->upload($this->summary())->assertCreated();
        $this->assertCloudError($this->upload($this->summary(['participants_count' => 133])), 409, 'summary_conflict');
        $this->assertSame(132, SessionSummary::query()->findOrFail('session-0001')->participants_count);
    }

    public function test_raw_chat_and_viewer_identity_are_rejected_by_the_contract(): void
    {
        $this->assertCloudError($this->upload($this->summary(['comments' => [['text' => 'LIGHTER', 'author' => 'Lan']]])), 400, 'invalid_request');
        $rounds = $this->summary()['rounds'];
        $rounds[0]['winner_display_name'] = 'Lan';
        $this->assertCloudError($this->upload($this->summary(['rounds' => $rounds])), 400, 'invalid_request');
        $this->assertSame(0, SessionSummaryReceipt::query()->count());
    }

    public function test_inconsistent_numbers_are_rejected(): void
    {
        $rounds = $this->summary()['rounds'];
        $cases = [
            'ended before started' => ['ended_at' => '2026-11-14T11:00:00.000Z'],
            'totals differ from rounds' => ['total_answers_count' => 500],
            'correct totals differ' => ['total_correct_answers_count' => 1],
            'round numbers out of order' => ['rounds' => [[...$rounds[0], 'round_number' => 2], [...$rounds[1], 'round_number' => 1]]],
            'more correct than answers' => ['rounds' => [[...$rounds[0], 'correct_answers_count' => 300], $rounds[1]], 'total_correct_answers_count' => 336],
            'winner without correct answer' => ['rounds' => [[...$rounds[0], 'correct_answers_count' => 0], $rounds[1]], 'total_correct_answers_count' => 36],
            'answers without participants' => ['participants_count' => 0],
            'unknown pinned package' => ['package_id' => 'pkg-unknown'],
            'package of another version' => ['game_pack_version' => '9.0.0'],
        ];
        foreach ($cases as $label => $overrides) {
            $response = $this->upload($this->summary(['session_id' => "session-{$label}", ...$overrides]));
            $this->assertSame(422, $response->status(), $label);
            $this->assertSame('summary_inconsistent', $response->json('error.code'), $label);
        }
        $this->assertSame(0, SessionSummaryReceipt::query()->count());
    }

    public function test_sessions_without_rounds_and_aborted_sessions_are_accepted(): void
    {
        $this->upload($this->summary(['session_id' => 'empty', 'final_session_state' => 'aborted', 'participants_count' => 0, 'total_answers_count' => 0, 'total_correct_answers_count' => 0, 'rounds' => []]))->assertCreated();
        $skipped = ['round_number' => 1, 'question_id' => 'q-1', 'round_outcome' => 'skipped', 'answers_count' => 5, 'correct_answers_count' => 0, 'has_winner' => false];
        $this->upload($this->summary(['session_id' => 'skipped', 'participants_count' => 3, 'total_answers_count' => 5, 'total_correct_answers_count' => 0, 'rounds' => [$skipped]]))->assertCreated();
    }

    public function test_a_device_can_only_upload_its_own_sessions(): void
    {
        $this->assertCloudError($this->upload($this->summary(['device_id' => 'another-device'])), 400, 'invalid_request');
        $this->assertCloudError($this->flushHeaders()->withToken($this->adminToken)->postJson('/v1/session-summaries', $this->summary()), 401, 'invalid_token');
        $this->assertCloudError($this->flushHeaders()->postJson('/v1/session-summaries', $this->summary()), 401, 'invalid_token');
    }
}
