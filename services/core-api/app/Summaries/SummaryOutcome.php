<?php

declare(strict_types=1);

namespace App\Summaries;

use App\Models\SessionSummaryReceipt;
use App\Support\UtcTime;

/** Kết quả upload: accepted (lần đầu) hoặc duplicate (đã nhận cùng nội dung). */
final readonly class SummaryOutcome
{
    public function __construct(public SessionSummaryReceipt $receipt, public bool $isNew) {}

    /** @return array<string, mixed> session-summary-receipt.v1 */
    public function toContract(): array
    {
        return [
            'schema_version' => 1,
            'session_id' => $this->receipt->session_id,
            'outcome' => $this->isNew ? 'accepted' : 'duplicate',
            'received_at' => UtcTime::format($this->receipt->received_at),
        ];
    }
}
