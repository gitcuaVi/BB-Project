<?php

declare(strict_types=1);

namespace App\Sync;

use App\Models\PublishedVersion;
use Carbon\CarbonImmutable;
use Illuminate\Support\Facades\DB;

/**
 * Deprecate/revoke một version. Chỉ tiến (available → deprecated → revoked): yêu cầu lùi hoặc lặp
 * lại là no-op, nên retry an toàn. Mỗi bước tiến ghi đúng một change vào feed.
 */
final class VersionLifecycle
{
    public function __construct(private readonly ChangeFeed $feed) {}

    /** @return bool true nếu trạng thái đã đổi */
    public function advance(PublishedVersion $version, ChangeType $change): bool
    {
        return DB::transaction(function () use ($version, $change) {
            $locked = PublishedVersion::query()->whereKey($version->id)->lockForUpdate()->sole();
            $target = $change->status();
            if ($target->rank() <= $locked->status->rank()) {
                $version->setRawAttributes($locked->getAttributes(), true);

                return false;
            }
            $locked->status = $target;
            $locked->save();
            $this->feed->record($locked, $change, CarbonImmutable::now('UTC'));
            $version->setRawAttributes($locked->getAttributes(), true);

            return true;
        });
    }
}
