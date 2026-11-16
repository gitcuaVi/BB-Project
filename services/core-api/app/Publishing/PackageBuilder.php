<?php

declare(strict_types=1);

namespace App\Publishing;

use App\Contracts\ContractValidator;
use App\Entitlements\AccessTier;
use App\Support\UtcTime;
use DateTimeInterface;
use LogicException;

/**
 * Dựng package của một version: questions.json (JCS của game-pack-content), danh sách file và
 * manifest đã ký. Mọi byte lưu vào blob store trước khi trả về; output được kiểm bằng chính schema
 * contract để Cloud không bao giờ phát hành package mà Studio sẽ từ chối.
 */
final class PackageBuilder
{
    private const MAX_MANIFEST_BYTES = 1_048_576;

    private const MAX_TOTAL_BYTES = 1_073_741_824;

    private const IMAGE_EXTENSIONS = ['image/png' => 'png', 'image/jpeg' => 'jpg', 'image/webp' => 'webp'];

    public function __construct(
        private readonly PackageBlobStore $blobs,
        private readonly PackageSigner $signer,
        private readonly ContractValidator $contracts,
    ) {}

    public function build(ReleaseContent $content, PackageIdentity $identity, DateTimeInterface $publishedAt, string $minimumStudioVersion): BuiltPackage
    {
        $files = [$this->questionsFile($content, $identity), ...array_map(self::imageFile(...), $content->images)];
        $totalSize = array_sum(array_column($files, 'size_bytes'));
        if ($totalSize > self::MAX_TOTAL_BYTES) {
            throw new LogicException('A content package holds at most 1 GiB');
        }

        $unsigned = [
            'schema_version' => 1,
            'package_id' => $identity->packageId,
            'game_pack_id' => $identity->gamePackId,
            'game_pack_version' => (string) $identity->version,
            'title' => $content->title,
            'category' => ['category_id' => $content->categoryId, 'title' => $content->categoryTitle],
            'published_at' => UtcTime::format($publishedAt),
            'minimum_studio_version' => $minimumStudioVersion,
            'content_schema_version' => 1,
            'question_count' => count($content->questions),
            'total_size_bytes' => $totalSize,
            'files' => $files,
        ];
        if ($content->accessTier !== AccessTier::Free) {
            // Không có = free (contract); chỉ ghi khi premium để manifest free giữ nguyên dạng cũ.
            $unsigned['access_tier'] = $content->accessTier->value;
        }
        $manifest = [...$unsigned, 'signature' => $this->signer->sign($unsigned)];
        $manifestBytes = CanonicalJson::encode($manifest);
        $this->assertContract('content-package-manifest', $manifestBytes);
        if (strlen($manifestBytes) > self::MAX_MANIFEST_BYTES) {
            throw new LogicException('A manifest is at most 1 MiB');
        }

        // Trả đúng bản đã lưu (thứ tự key JCS) để response publish trùng byte với response đọc lại.
        return new BuiltPackage(json_decode($manifestBytes, true, 64, JSON_THROW_ON_ERROR), $this->blobs->put($manifestBytes), strlen($manifestBytes), $files);
    }

    /** @return array{path: string, role: string, media_type: string, size_bytes: int, sha256: string} */
    private function questionsFile(ReleaseContent $content, PackageIdentity $identity): array
    {
        $bytes = CanonicalJson::encode([
            'schema_version' => 1,
            'game_pack_id' => $identity->gamePackId,
            'game_pack_version' => (string) $identity->version,
            'questions' => $content->questions,
        ]);
        $this->assertContract('game-pack-content', $bytes);

        return ['path' => 'questions.json', 'role' => 'questions', 'media_type' => 'application/json', 'size_bytes' => strlen($bytes), 'sha256' => $this->blobs->put($bytes)];
    }

    /**
     * @param  array{asset_id: string, media_type: string, size_bytes: int, sha256: string}  $image
     * @return array{path: string, role: string, asset_id: string, media_type: string, size_bytes: int, sha256: string}
     */
    private static function imageFile(array $image): array
    {
        $extension = self::IMAGE_EXTENSIONS[$image['media_type']] ?? throw new LogicException("Unsupported image type {$image['media_type']}");

        return ['path' => "images/{$image['asset_id']}.{$extension}", 'role' => 'image', ...$image];
    }

    private function assertContract(string $contract, string $json): void
    {
        $error = $this->contracts->errorFor($contract, ContractValidator::decode($json));
        if ($error !== null) {
            throw new LogicException("Built {$contract} violates its contract: {$error}");
        }
    }
}
