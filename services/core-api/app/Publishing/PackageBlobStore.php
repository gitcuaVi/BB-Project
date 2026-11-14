<?php

declare(strict_types=1);

namespace App\Publishing;

use Illuminate\Contracts\Filesystem\Filesystem;
use RuntimeException;

/**
 * Byte của package (questions, ảnh, manifest) lưu theo SHA-256 (content-addressed) nên ghi lại là
 * idempotent và một byte đã phát hành không bao giờ bị ghi đè bằng nội dung khác.
 */
final class PackageBlobStore
{
    public function __construct(private readonly Filesystem $disk) {}

    /** Lưu và trả về sha256 hex. */
    public function put(string $bytes): string
    {
        $sha256 = hash('sha256', $bytes);
        $path = self::path($sha256);
        if ($this->disk->exists($path)) {
            if ($this->disk->size($path) !== strlen($bytes)) {
                throw new RuntimeException("Stored package blob {$sha256} has an unexpected size");
            }

            return $sha256;
        }
        if (! $this->disk->put($path, $bytes)) {
            throw new RuntimeException("Cannot store package blob {$sha256}");
        }

        return $sha256;
    }

    /** Đọc lại và kiểm checksum, để byte hỏng trên storage không được phục vụ như byte đã ký. */
    public function get(string $sha256): string
    {
        $bytes = $this->disk->get(self::path($sha256));
        if ($bytes === null || hash('sha256', $bytes) !== $sha256) {
            throw new RuntimeException("Package blob {$sha256} is missing or corrupt");
        }

        return $bytes;
    }

    private static function path(string $sha256): string
    {
        return 'packages/blobs/'.substr($sha256, 0, 2).'/'.$sha256;
    }
}
