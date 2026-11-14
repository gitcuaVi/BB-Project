<?php

declare(strict_types=1);

namespace App\Catalog;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;

/**
 * Kiểm ảnh upload từ chính nội dung file (magic bytes + giải mã header), không tin tên file hay
 * Content-Type. Chỉ nhận PNG/JPEG/WebP (không SVG vì có thể chứa script), ≤ 5 MiB, 1–8192 px.
 */
final class AssetInspector
{
    public const MAX_BYTES = 5_242_880;

    public const MAX_DIMENSION = 8192;

    /** @return array{media_type: string, width: int, height: int} */
    public function inspect(string $bytes): array
    {
        $size = strlen($bytes);
        if ($size === 0 || $size > self::MAX_BYTES) {
            throw new CloudApiException(CloudErrorCode::AssetInvalid, 'image must be 1 byte to 5 MiB');
        }
        $sniffed = self::sniff($bytes) ?? throw new CloudApiException(CloudErrorCode::AssetInvalid, 'only PNG, JPEG and WebP images are accepted');
        $info = @getimagesizefromstring($bytes);
        if ($info === false || $info['mime'] !== $sniffed) {
            throw new CloudApiException(CloudErrorCode::AssetInvalid, 'image data is corrupt');
        }
        [$width, $height] = $info;
        if ($width < 1 || $height < 1 || $width > self::MAX_DIMENSION || $height > self::MAX_DIMENSION) {
            throw new CloudApiException(CloudErrorCode::AssetInvalid, 'image dimensions must be 1 to 8192 px');
        }

        return ['media_type' => $sniffed, 'width' => $width, 'height' => $height];
    }

    private static function sniff(string $bytes): ?string
    {
        return match (true) {
            str_starts_with($bytes, "\x89PNG\r\n\x1A\n") => 'image/png',
            str_starts_with($bytes, "\xFF\xD8\xFF") => 'image/jpeg',
            str_starts_with($bytes, 'RIFF') && substr($bytes, 8, 4) === 'WEBP' => 'image/webp',
            default => null,
        };
    }
}
