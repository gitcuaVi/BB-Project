<?php

declare(strict_types=1);

namespace App\Publishing;

use App\Models\PublishedVersion;
use App\Support\UtcTime;

/** Dựng `published_version` của catalog-published-version-response.v1. */
final class PublishedVersionPresenter
{
    /** @return array<string, mixed> */
    public static function version(PublishedVersion $version): array
    {
        return array_filter([
            'package_id' => $version->id,
            'game_pack_id' => $version->game_pack_id,
            'game_pack_version' => $version->game_pack_version,
            'version_bump' => $version->version_bump->value,
            'republished_from_version' => $version->republished_from_version,
            'status' => $version->status->value,
            'published_at' => UtcTime::format($version->published_at),
            'minimum_studio_version' => $version->minimum_studio_version,
            'question_count' => $version->question_count,
            'total_size_bytes' => $version->total_size_bytes,
            'manifest_sha256' => $version->manifest_sha256,
            'manifest_size_bytes' => $version->manifest_size_bytes,
        ], fn (mixed $value) => $value !== null);
    }
}
