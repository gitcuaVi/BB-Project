<?php

declare(strict_types=1);

namespace App\Catalog;

use App\Models\CatalogAsset;
use App\Models\Category;
use App\Models\GamePack;
use App\Models\Question;
use App\Support\UtcTime;

/** Dựng body response theo các schema catalog-*.v1. Field optional null thì bỏ hẳn. */
final class CatalogPresenter
{
    /** @return array<string, mixed> */
    public static function category(Category $category): array
    {
        return self::withoutNulls([
            'category_id' => $category->id,
            'title' => $category->title,
            'description' => $category->description,
            'game_pack_count' => (int) ($category->game_packs_count ?? $category->gamePacks()->count()),
            'created_at' => UtcTime::format($category->created_at),
            'updated_at' => UtcTime::format($category->updated_at),
        ]);
    }

    /** @return array<string, mixed> */
    public static function gamePack(GamePack $pack): array
    {
        return self::withoutNulls([
            'game_pack_id' => $pack->id,
            'category_id' => $pack->category_id,
            'title' => $pack->title,
            'description' => $pack->description,
            'access_tier' => $pack->access_tier->value,
            'status' => $pack->status->value,
            'question_count' => (int) ($pack->questions_count ?? $pack->questions()->count()),
            'latest_published_version' => $pack->latest_published_version,
            'created_at' => UtcTime::format($pack->created_at),
            'updated_at' => UtcTime::format($pack->updated_at),
        ]);
    }

    /** @return array<string, mixed> */
    public static function questionEntry(Question $question): array
    {
        return [
            'game_pack_id' => $question->game_pack_id,
            'position' => $question->position,
            'updated_at' => UtcTime::format($question->updated_at),
            'question' => $question->toContract(),
        ];
    }

    /** @return array<string, mixed> */
    public static function asset(CatalogAsset $asset): array
    {
        return [
            'asset_id' => $asset->id,
            'game_pack_id' => $asset->game_pack_id,
            'role' => 'image',
            'media_type' => $asset->media_type,
            'size_bytes' => $asset->size_bytes,
            'sha256' => $asset->sha256,
            'width' => $asset->width,
            'height' => $asset->height,
            'created_at' => UtcTime::format($asset->created_at),
        ];
    }

    /**
     * @param  array<string, mixed>  $values
     * @return array<string, mixed>
     */
    private static function withoutNulls(array $values): array
    {
        return array_filter($values, fn ($value) => $value !== null);
    }
}
