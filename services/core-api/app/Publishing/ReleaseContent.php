<?php

declare(strict_types=1);

namespace App\Publishing;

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
    ) {}

    /** Dấu vân tay nội dung (không gồm version/package_id/thời điểm) để publish idempotent. */
    public function fingerprint(): string
    {
        return hash('sha256', CanonicalJson::encode([
            'title' => $this->title,
            'category' => ['category_id' => $this->categoryId, 'title' => $this->categoryTitle],
            'questions' => $this->questions,
            'images' => $this->images,
        ]));
    }
}
