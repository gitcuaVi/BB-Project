<?php

declare(strict_types=1);

namespace App\Sync;

use App\Models\CatalogChange;
use App\Models\PublishedVersion;
use App\Support\UtcTime;
use Carbon\CarbonImmutable;
use DateTimeInterface;
use Illuminate\Support\Facades\DB;
use LogicException;

/**
 * Change feed của catalog cho Studio (sync-changes.v1). Append-only, thứ tự theo sequence.
 * Đọc lại cùng cursor luôn ra cùng trang (trừ server_time), nên trang bị ngắt giữa chừng được tải
 * lại an toàn; mỗi version nhận mỗi loại change tối đa một lần.
 */
final class ChangeFeed
{
    public const DEFAULT_PAGE_SIZE = 100;

    public const MAX_PAGE_SIZE = 200;

    /** Phải gọi trong transaction của thao tác tạo ra change (publish/deprecate/revoke). */
    public function record(PublishedVersion $version, ChangeType $type, DateTimeInterface $changedAt): void
    {
        if (DB::transactionLevel() === 0) {
            throw new LogicException('Catalog changes are recorded inside the transaction that causes them');
        }
        DB::table('catalog_feed_locks')->where('id', 1)->lockForUpdate()->first();
        CatalogChange::query()->firstOrCreate(
            ['published_version_id' => $version->id, 'change_type' => $type],
            ['game_pack_id' => $version->game_pack_id, 'changed_at' => $changedAt],
        );
    }

    /** @return array<string, mixed> sync-changes.v1; cursor null = full sync từ đầu feed */
    public function page(?string $cursor, int $limit): array
    {
        $latest = (int) CatalogChange::query()->max('sequence');
        $after = $cursor === null ? 0 : SyncCursor::decode($cursor, $latest);
        $rows = CatalogChange::query()->with('publishedVersion')->where('sequence', '>', $after)->orderBy('sequence')->limit($limit + 1)->get();
        $page = $rows->take($limit);

        return [
            'schema_version' => 1,
            'next_cursor' => SyncCursor::encode($page->isEmpty() ? $after : $page->last()->sequence),
            'has_more' => $rows->count() > $limit,
            'server_time' => UtcTime::format(CarbonImmutable::now('UTC')),
            'changes' => $page->map(self::present(...))->values()->all(),
        ];
    }

    /** Sequence mà cursor đại diện (client đã commit tới đây). */
    public function sequenceOf(string $cursor): int
    {
        return SyncCursor::decode($cursor, (int) CatalogChange::query()->max('sequence'));
    }

    /** @return array<string, mixed> */
    private static function present(CatalogChange $change): array
    {
        $version = $change->publishedVersion;
        $entry = [
            'change_id' => "change-{$change->sequence}",
            'change_type' => $change->change_type->value,
            'game_pack_id' => $change->game_pack_id,
            'package_id' => $version->id,
            'game_pack_version' => $version->game_pack_version,
            'changed_at' => UtcTime::format($change->changed_at),
        ];
        if ($change->change_type !== ChangeType::Published) {
            return $entry;
        }

        return [...$entry, 'manifest_sha256' => $version->manifest_sha256, 'manifest_size_bytes' => $version->manifest_size_bytes, 'minimum_studio_version' => $version->minimum_studio_version];
    }
}
