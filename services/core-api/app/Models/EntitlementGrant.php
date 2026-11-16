<?php

declare(strict_types=1);

namespace App\Models;

use App\Entitlements\GrantKind;
use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Model;

/**
 * Quyền lẻ trên một game pack/theme/voice; duy nhất theo (user, kind, item).
 *
 * @property int $id
 * @property string $user_id
 * @property GrantKind $kind
 * @property string $item_id
 * @property CarbonImmutable|null $expires_at
 * @property CarbonImmutable $updated_at
 */
class EntitlementGrant extends Model
{
    public const CREATED_AT = null;

    protected $dateFormat = 'Y-m-d H:i:s.v';

    protected $fillable = ['user_id', 'kind', 'item_id', 'expires_at'];

    /** @return array<string, string|class-string> */
    protected function casts(): array
    {
        return ['kind' => GrantKind::class, 'expires_at' => 'immutable_datetime', 'updated_at' => 'immutable_datetime'];
    }
}
