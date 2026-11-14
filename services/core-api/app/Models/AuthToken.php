<?php

declare(strict_types=1);

namespace App\Models;

use App\Identity\TokenSubject;
use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Concerns\HasUlids;
use Illuminate\Database\Eloquent\Model;

/**
 * Access/refresh token của người dùng hoặc thiết bị; chỉ lưu SHA-256 của token.
 *
 * @property string $id
 * @property TokenSubject $subject_type
 * @property string $subject_id
 * @property string $kind
 * @property string $token_hash
 * @property string $family_id
 * @property list<string> $scopes
 * @property CarbonImmutable $expires_at
 * @property CarbonImmutable|null $revoked_at
 * @property string|null $replaced_by_id
 * @property CarbonImmutable $created_at
 */
class AuthToken extends Model
{
    use HasUlids;

    public const KIND_ACCESS = 'access';

    public const KIND_REFRESH = 'refresh';

    public $timestamps = false;

    protected $fillable = ['subject_type', 'subject_id', 'kind', 'token_hash', 'family_id', 'scopes', 'expires_at', 'revoked_at', 'replaced_by_id', 'created_at'];

    /** @return array<string, string|class-string> */
    protected function casts(): array
    {
        return [
            'subject_type' => TokenSubject::class,
            'scopes' => 'array',
            'expires_at' => 'immutable_datetime',
            'revoked_at' => 'immutable_datetime',
            'created_at' => 'immutable_datetime',
        ];
    }
}
