<?php

declare(strict_types=1);

namespace App\Publishing;

/** Package đã dựng và lưu: manifest đã ký, checksum/size của byte manifest và danh sách file. */
final readonly class BuiltPackage
{
    /**
     * @param  array<string, mixed>  $manifest
     * @param  list<array<string, mixed>>  $files
     */
    public function __construct(
        public array $manifest,
        public string $manifestSha256,
        public int $manifestSizeBytes,
        public array $files,
    ) {}
}
