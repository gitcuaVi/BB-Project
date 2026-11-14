<?php

declare(strict_types=1);

namespace App\Models;

use App\Sync\ChangeType;
use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use LogicException;

/**
 * Một dòng của change feed (append-only): không sửa, không xóa.
 *
 * @property int $sequence
 * @property ChangeType $change_type
 * @property string $game_pack_id
 * @property string $published_version_id
 * @property CarbonImmutable $changed_at
 * @property PublishedVersion $publishedVersion
 */
class CatalogChange extends Model
{
    protected $primaryKey = 'sequence';

    public $timestamps = false;

    protected $dateFormat = 'Y-m-d H:i:s.v';

    protected $fillable = ['change_type', 'game_pack_id', 'published_version_id', 'changed_at'];

    protected static function booted(): void
    {
        static::updating(fn () => throw new LogicException('The catalog change feed is append-only'));
        static::deleting(fn () => throw new LogicException('The catalog change feed is append-only'));
    }

    /** @return BelongsTo<PublishedVersion, $this> */
    public function publishedVersion(): BelongsTo
    {
        return $this->belongsTo(PublishedVersion::class);
    }

    /** @return array<string, string|class-string> */
    protected function casts(): array
    {
        return ['sequence' => 'integer', 'change_type' => ChangeType::class, 'changed_at' => 'immutable_datetime'];
    }
}
