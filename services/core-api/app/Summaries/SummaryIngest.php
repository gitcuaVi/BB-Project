<?php

declare(strict_types=1);

namespace App\Summaries;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\Device;
use App\Models\SessionSummary;
use App\Models\SessionSummaryReceipt;
use App\Publishing\CanonicalJson;
use Carbon\CarbonImmutable;
use Illuminate\Database\UniqueConstraintViolationException;
use Illuminate\Support\Facades\DB;

/**
 * Nhận summary idempotent theo session_id. Nội dung so bằng SHA-256 của JCS body, nên thứ tự key
 * hay khoảng trắng khác nhau vẫn là cùng nội dung. Cùng nội dung → duplicate (received_at lần
 * đầu); khác nội dung → summary_conflict, không ghi đè. Hai upload đồng thời được unique key chặn.
 */
final class SummaryIngest
{
    public function __construct(private readonly SummaryRules $rules) {}

    /** @param  array<string, mixed>  $summary  body đã qua schema session-summary */
    public function ingest(Device $device, array $summary): SummaryOutcome
    {
        if ($summary['device_id'] !== $device->id) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'device_id must be the authenticated device');
        }
        $sessionId = (string) $summary['session_id'];
        $checksum = hash('sha256', CanonicalJson::encode($summary));
        $existing = SessionSummaryReceipt::query()->whereKey($sessionId)->first();
        if ($existing !== null) {
            return self::repeat($existing, $checksum);
        }
        $this->rules->check($summary);

        try {
            return DB::transaction(fn () => self::store($device, $summary, $checksum));
        } catch (UniqueConstraintViolationException) {
            // Upload song song cùng session_id: bản kia đã thắng, so nội dung với nó.
            return self::repeat(SessionSummaryReceipt::query()->whereKey($sessionId)->sole(), $checksum);
        }
    }

    /** @param  array<string, mixed>  $summary */
    private static function store(Device $device, array $summary, string $checksum): SummaryOutcome
    {
        $receivedAt = CarbonImmutable::now('UTC');
        $receipt = SessionSummaryReceipt::create(['session_id' => $summary['session_id'], 'content_sha256' => $checksum, 'received_at' => $receivedAt]);
        $rounds = $summary['rounds'];
        // Chỉ lưu field tổng hợp có trong contract; không có dữ liệu người xem nào để lưu.
        SessionSummary::create([
            'session_id' => $summary['session_id'],
            'device_id' => $device->id,
            'user_id' => $device->user_id,
            'game_pack_id' => $summary['game_pack_id'],
            'game_pack_version' => $summary['game_pack_version'],
            'package_id' => $summary['package_id'],
            'studio_version' => $summary['studio_version'],
            'final_session_state' => $summary['final_session_state'],
            'started_at' => new CarbonImmutable($summary['started_at']),
            'ended_at' => new CarbonImmutable($summary['ended_at']),
            'platforms' => $summary['platforms'],
            'participants_count' => $summary['participants_count'],
            'answers_count' => $summary['total_answers_count'],
            'correct_answers_count' => $summary['total_correct_answers_count'],
            'rounds_count' => count($rounds),
            'scored_rounds_count' => count(array_filter($rounds, fn (array $round) => $round['round_outcome'] === 'scored')),
            'rounds' => $rounds,
            'received_at' => $receivedAt,
        ]);

        return new SummaryOutcome($receipt, true);
    }

    private static function repeat(SessionSummaryReceipt $receipt, string $checksum): SummaryOutcome
    {
        if (! hash_equals($receipt->content_sha256, $checksum)) {
            throw new CloudApiException(CloudErrorCode::SummaryConflict);
        }

        return new SummaryOutcome($receipt, false);
    }
}
