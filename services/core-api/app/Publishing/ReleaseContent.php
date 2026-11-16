<?php

declare(strict_types=1);

namespace App\Publishing;

use App\Entitlements\AccessTier;

/**
 * Nội dung sẽ thành một version: lấy từ bản nháp (publish) hoặc từ version cũ (republish). Byte
 * của ảnh đã nằm trong blob store; ở đây chỉ giữ metadata.
 */
final readonly class ReleaseContent
{
    /**
     * @param  list<array<string, mixed>>  $questions  game-pack-content question, có question_id
     * @param  list<array{asset_id: string, media_type: string, size_bytes: int, sha256: string}>  $images
     */
    public function __construct(
        public string $title,
        public string $categoryId,
        public string $categoryTitle,
        public array $questions,
        public array $images,
        public AccessTier $accessTier = AccessTier::Free,
    ) {}

    /**
     * Dấu vân tay nội dung (không gồm version/package_id/thời điểm) để publish idempotent. Tier chỉ
     * góp vào khi premium, nên fingerprint của version free có trước 12.06 không đổi.
     */
    public function fingerprint(): string
    {
        $content = [
            'title' => $this->title,
            'category' => ['category_id' => $this->categoryId, 'title' => $this->categoryTitle],
            'questions' => $this->questions,
            'images' => $this->images,
        ];

        return hash('sha256', CanonicalJson::encode($this->accessTier === AccessTier::Free ? $content : [...$content, 'access_tier' => $this->accessTier->value]));
    }
}
