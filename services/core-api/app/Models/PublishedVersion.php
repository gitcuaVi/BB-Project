<?php

declare(strict_types=1);

namespace App\Models;

use App\Entitlements\AccessTier;
use App\Publishing\VersionBump;
use App\Sync\PackageStatus;
use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Concerns\HasUlids;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;
use LogicException;

/**
 * Một version đã publish (id = package_id). Immutable: chỉ `status` được tiến (12.04); mọi sửa
 * hoặc xóa khác bị chặn ở model. Rollback tạo version mới.
 *
 * @property string $id
 * @property string $game_pack_id
 * @property string $game_pack_version
 * @property int $version_major
 * @property int $version_minor
 * @property int $version_patch
 * @property VersionBump $version_bump
 * @property string|null $republished_from_version
 * @property PackageStatus $status
 * @property string $title
 * @property string $category_id
 * @property string $category_title
 * @property string $minimum_studio_version
 * @property int $question_count
 * @property int $total_size_bytes
 * @property string $manifest_sha256
 * @property int $manifest_size_bytes
 * @property string $content_fingerprint
 * @property string|null $published_by
 * @property CarbonImmutable $published_at
 * @property AccessTier $access_tier
 */
class PublishedVersion extends Model
{
    use HasUlids;

    public $timestamps = false;

    /** Giữ mili-giây để published_at trùng đúng giá trị đã ký trong manifest. */
    protected $dateFormat = 'Y-m-d H:i:s.v';

    protected $fillable = [
        'id', 'game_pack_id', 'game_pack_version', 'version_major', 'version_minor', 'version_patch', 'version_bump',
        'republished_from_version', 'status', 'title', 'category_id', 'category_title', 'minimum_studio_version',
        'question_count', 'total_size_bytes', 'manifest_sha256', 'manifest_size_bytes', 'content_fingerprint',
        'published_by', 'published_at', 'access_tier',
    ];

    protected static function booted(): void
    {
        static::updating(function (self $version): void {
            if (array_diff(array_keys($version->getDirty()), ['status']) !== []) {
                throw new LogicException('Published versions are immutable; publish a new version instead');
            }
        });
        static::deleting(fn () => throw new LogicException('Published versions are never deleted; revoke them instead'));
    }

    /** @return BelongsTo<GamePack, $this> */
    public function gamePack(): BelongsTo
    {
        return $this->belongsTo(GamePack::class);
    }

    /** @return HasMany<PublishedPackageFile, $this> */
    public function files(): HasMany
    {
        return $this->hasMany(PublishedPackageFile::class)->orderBy('id');
    }

    /**
     * @param  Builder<self>  $query
     * @return Builder<self>
     */
    public function scopeNewestFirst(Builder $query): Builder
    {
        return $query->orderByDesc('version_major')->orderByDesc('version_minor')->orderByDesc('version_patch');
    }

    /** @return array<string, string|class-string> */
    protected function casts(): array
    {
        return [
            'version_bump' => VersionBump::class,
            'status' => PackageStatus::class,
            'access_tier' => AccessTier::class,
            'version_major' => 'integer', 'version_minor' => 'integer', 'version_patch' => 'integer',
            'question_count' => 'integer', 'total_size_bytes' => 'integer', 'manifest_size_bytes' => 'integer',
            'published_at' => 'immutable_datetime',
        ];
    }
}
