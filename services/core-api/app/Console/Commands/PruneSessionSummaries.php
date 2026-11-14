<?php

declare(strict_types=1);

namespace App\Console\Commands;

use App\Models\SessionSummary;
use Carbon\CarbonImmutable;
use Illuminate\Console\Command;

/**
 * Retention: xóa số liệu summary của phiên kết thúc trước (now - retention_days). Receipt
 * (session_id + checksum, không có số liệu) được giữ để upload lặp muộn vẫn là duplicate và không
 * tạo lại báo cáo đã xóa. Chạy hằng ngày qua scheduler; idempotent.
 */
final class PruneSessionSummaries extends Command
{
    protected $signature = 'core:prune-session-summaries';

    protected $description = 'Xóa session summary quá thời hạn lưu (core.summaries.retention_days)';

    public function handle(): int
    {
        $days = (int) config('core.summaries.retention_days');
        if ($days < 1) {
            $this->error('core.summaries.retention_days must be at least 1');

            return self::INVALID;
        }
        $cutoff = CarbonImmutable::now('UTC')->subDays($days);
        $deleted = SessionSummary::query()->where('ended_at', '<', $cutoff)->delete();
        $this->info("Deleted {$deleted} session summaries that ended before {$cutoff->toIso8601String()}.");

        return self::SUCCESS;
    }
}
