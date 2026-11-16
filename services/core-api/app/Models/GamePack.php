<?php

declare(strict_types=1);

namespace App\Models;

use App\Catalog\GamePackStatus;
use App\Entitlements\AccessTier;
use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Concerns\HasUlids;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;

/**
 * Bản nháp game pack.
 *
 * @property string $id
 * @property string $category_id
 * @property string $title
 * @property string|null $description
 * @property GamePackStatus $status
 * @property AccessTier $access_tier
 * @property string|null $latest_published_version
 * @property CarbonImmutable $created_at
 * @property CarbonImmutable $updated_at
 * @property int|null $questions_count
 */
class GamePack extends Model
{
    use HasUlids;

    protected $fillable = ['category_id', 'title', 'description', 'access_tier', 'status', 'latest_published_version'];

    /** @return BelongsTo<Category, $this> */
    public function category(): BelongsTo
    {
        return $this->belongsTo(Category::class);
    }

    /** @return HasMany<Question, $this> */
    public function questions(): HasMany
    {
        return $this->hasMany(Question::class)->orderBy('position');
    }

    /** @return HasMany<CatalogAsset, $this> */
    public function assets(): HasMany
    {
        return $this->hasMany(CatalogAsset::class);
    }

    /** @return array<string, string|class-string> */
    protected function casts(): array
    {
        return ['status' => GamePackStatus::class, 'access_tier' => AccessTier::class, 'created_at' => 'immutable_datetime', 'updated_at' => 'immutable_datetime'];
    }
}
