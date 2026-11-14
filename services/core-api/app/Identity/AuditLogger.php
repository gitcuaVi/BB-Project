<?php

declare(strict_types=1);

namespace App\Identity;

use App\Models\AuditLog;

/**
 * Ghi audit log cho thao tác nhạy cảm. Metadata chỉ chứa dữ liệu không nhạy cảm: không token,
 * mật khẩu, activation code, email đầy đủ hay IP thô.
 */
final class AuditLogger
{
    /** @param  array<string, scalar|null>  $metadata */
    public function record(
        string $action,
        ?TokenSubject $actorType,
        ?string $actorId,
        ?string $subjectType,
        ?string $subjectId,
        ?string $requestId,
        array $metadata = [],
    ): void {
        AuditLog::create([
            'occurred_at' => now(),
            'action' => $action,
            'actor_type' => $actorType?->value,
            'actor_id' => $actorId,
            'subject_type' => $subjectType,
            'subject_id' => $subjectId,
            'request_id' => $requestId,
            'metadata' => $metadata,
        ]);
    }

    /** Dấu vết không đảo ngược được của IP/email để phát hiện brute force mà không lưu dữ liệu thô. */
    public static function fingerprint(string $value): string
    {
        return substr(hash_hmac('sha256', $value, (string) config('app.key')), 0, 16);
    }
}
