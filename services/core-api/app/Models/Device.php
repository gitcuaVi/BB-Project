<?php

declare(strict_types=1);

namespace App\Models;

use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Concerns\HasUlids;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

/**
 * Một cài đặt Studio đã activate cho một người dùng.
 *
 * @property string $id
 * @property string $user_id
 * @property string $device_name
 * @property string $os_platform
 * @property string $studio_version
 * @property CarbonImmutable $activated_at
 * @property CarbonImmutable|null $last_seen_at
 * @property CarbonImmutable|null $revoked_at
 */
class Device extends Model
{
    use HasUlids;

    public $timestamps = false;

    protected $fillable = ['user_id', 'device_name', 'os_platform', 'studio_version', 'activated_at', 'last_seen_at', 'revoked_at'];

    /** @return BelongsTo<User, $this> */
    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    public function isRevoked(): bool
    {
        return $this->revoked_at !== null;
    }

    /** @return array<string, string> */
    protected function casts(): array
    {
        return ['activated_at' => 'immutable_datetime', 'last_seen_at' => 'immutable_datetime', 'revoked_at' => 'immutable_datetime'];
    }
}
