<?php

declare(strict_types=1);

namespace App\Publishing;

/** Định danh của version sắp phát hành. */
final readonly class PackageIdentity
{
    public function __construct(
        public string $packageId,
        public string $gamePackId,
        public SemanticVersion $version,
    ) {}
}
