<?php

declare(strict_types=1);

namespace App\Models;

use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Concerns\HasUlids;
use Illuminate\Database\Eloquent\Model;

/**
 * Activation code dùng một lần; chỉ lưu SHA-256 của code.
 *
 * @property string $id
 * @property string $user_id
 * @property string $code_hash
 * @property CarbonImmutable $expires_at
 * @property CarbonImmutable|null $used_at
 * @property string|null $device_id
 */
class ActivationCode extends Model
{
    use HasUlids;

    public $timestamps = false;

    protected $fillable = ['user_id', 'code_hash', 'expires_at', 'used_at', 'device_id', 'created_at'];

    /** @return array<string, string> */
    protected function casts(): array
    {
        return ['expires_at' => 'immutable_datetime', 'used_at' => 'immutable_datetime', 'created_at' => 'immutable_datetime'];
    }
}
