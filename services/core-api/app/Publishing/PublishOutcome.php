<?php

declare(strict_types=1);

namespace App\Publishing;

use App\Models\PublishedVersion;

/** Kết quả publish: version (mới hoặc version mới nhất khi nội dung không đổi) và manifest. */
final readonly class PublishOutcome
{
    /** @param  array<string, mixed>  $manifest */
    public function __construct(
        public PublishedVersion $version,
        public array $manifest,
        public bool $isNewVersion,
    ) {}
}
