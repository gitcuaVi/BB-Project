<?php

declare(strict_types=1);

namespace App\Models;

use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Model;

/**
 * Plan của tài khoản do admin hoặc billing đặt.
 *
 * @property string $user_id
 * @property string $plan
 * @property string $source
 * @property CarbonImmutable|null $expires_at
 * @property CarbonImmutable $updated_at
 */
class Subscription extends Model
{
    protected $primaryKey = 'user_id';

    protected $keyType = 'string';

    public $incrementing = false;

    public const CREATED_AT = null;

    protected $dateFormat = 'Y-m-d H:i:s.v';

    protected $fillable = ['user_id', 'plan', 'source', 'expires_at'];

    /** @return array<string, string> */
    protected function casts(): array
    {
        return ['expires_at' => 'immutable_datetime', 'updated_at' => 'immutable_datetime'];
    }
}
