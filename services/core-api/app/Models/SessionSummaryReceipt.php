<?php

declare(strict_types=1);

namespace App\Models;

use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Model;

/**
 * Khóa idempotency của upload summary: session_id, checksum JCS của body và lần nhận đầu.
 *
 * @property string $session_id
 * @property string $content_sha256
 * @property CarbonImmutable $received_at
 */
class SessionSummaryReceipt extends Model
{
    protected $primaryKey = 'session_id';

    protected $keyType = 'string';

    public $incrementing = false;

    public $timestamps = false;

    protected $dateFormat = 'Y-m-d H:i:s.v';

    protected $fillable = ['session_id', 'content_sha256', 'received_at'];

    /** @return array<string, string> */
    protected function casts(): array
    {
        return ['received_at' => 'immutable_datetime'];
    }
}
