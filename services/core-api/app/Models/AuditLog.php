<?php

declare(strict_types=1);

namespace App\Models;

use Illuminate\Database\Eloquent\Concerns\HasUlids;
use Illuminate\Database\Eloquent\Model;

/** Nhật ký thao tác nhạy cảm (đăng nhập, device, token). Append-only, không chứa secret. */
class AuditLog extends Model
{
    use HasUlids;

    public $timestamps = false;

    protected $fillable = ['occurred_at', 'action', 'actor_type', 'actor_id', 'subject_type', 'subject_id', 'request_id', 'metadata'];

    /** @return array<string, string> */
    protected function casts(): array
    {
        return ['occurred_at' => 'immutable_datetime', 'metadata' => 'array'];
    }
}
