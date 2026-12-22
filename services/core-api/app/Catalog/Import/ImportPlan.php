<?php

declare(strict_types=1);

namespace App\Catalog\Import;

use App\Models\GamePack;
use App\Models\Question;
use App\Publishing\CanonicalJson;

/**
 * Khác biệt giữa file và bản nháp. Câu hỏi được nhận ra theo nội dung câu hỏi (không phân biệt hoa
 * thường), nên sửa đáp án hay đổi thứ tự vẫn giữ question_id; sửa chính câu hỏi là xóa câu cũ, thêm
 * câu mới. Số liệu tính ngay lúc so sánh vì các Question sẽ bị sửa khi áp dụng.
 */
final class ImportPlan
{
    /**
     * @param  GamePack|null  $pack  null khi chưa có bộ nào mang tên này
     * @param  list<array{content: array<string, mixed>, existing: Question|null}>  $entries  theo thứ tự trong file
     * @param  list<Question>  $missing  câu có trong bản nháp nhưng không có trong file
     */
    private function __construct(
        public readonly ?GamePack $pack,
        public readonly array $entries,
        public readonly array $missing,
        public readonly int $added,
        public readonly int $changed,
        private readonly bool $isReordered,
    ) {}

    /** @param  non-empty-list<array<string, mixed>>  $contents */
    public static function between(?GamePack $pack, array $contents): self
    {
        $existing = [];
        $missing = [];
        foreach ($pack?->questions()->get() ?? [] as $question) {
            if (isset($question->content['image_asset_id'])) {
                throw new QuestionImportException(['Bộ này có câu hỏi kèm ảnh, CSV không giữ được ảnh. Hãy nhập vào một bộ khác tên.']);
            }
            $key = CellText::key((string) $question->content['prompt']);
            if (isset($existing[$key])) {
                $missing[] = $question;
            } else {
                $existing[$key] = $question;
            }
        }
        $entries = [];
        $added = 0;
        $changed = 0;
        $isReordered = false;
        foreach ($contents as $index => $content) {
            $key = CellText::key((string) $content['prompt']);
            $question = $existing[$key] ?? null;
            unset($existing[$key]);
            $entries[] = ['content' => $content, 'existing' => $question];
            if ($question === null) {
                $added++;

                continue;
            }
            $changed += CanonicalJson::encode($question->content) === CanonicalJson::encode($content) ? 0 : 1;
            $isReordered = $isReordered || $question->position !== $index + 1;
        }

        return new self($pack, $entries, [...$missing, ...array_values($existing)], $added, $changed, $isReordered);
    }

    public function unchanged(): int
    {
        return count($this->entries) - $this->added - $this->changed;
    }

    public function hasChanges(): bool
    {
        return $this->added + $this->changed + count($this->missing) > 0 || $this->isReordered;
    }
}
