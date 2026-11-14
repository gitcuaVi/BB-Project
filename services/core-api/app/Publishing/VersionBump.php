<?php

declare(strict_types=1);

namespace App\Publishing;

/**
 * Mức tăng version so với version mới nhất (quy tắc của content-package-manifest):
 * MAJOR khi xóa câu hỏi hoặc đổi loại/đáp án/choices (Studio đang chấm theo bản cũ sẽ chấm khác),
 * MINOR khi chỉ thêm câu hỏi, PATCH khi sửa mọi thứ khác (chữ, thứ tự, thời gian, điểm, ảnh,
 * metadata, minimum_studio_version). So theo question_id.
 */
enum VersionBump: string
{
    case Initial = 'initial';
    case Major = 'major';
    case Minor = 'minor';
    case Patch = 'patch';

    /** Các field mà đổi giá trị sẽ đổi kết quả chấm. */
    private const SCORING_FIELDS = ['question_type', 'answer', 'choices'];

    /**
     * @param  list<array<string, mixed>>  $previous  câu hỏi của version mới nhất
     * @param  list<array<string, mixed>>  $next  câu hỏi sẽ publish
     * @return self|null null khi không có gì khác (theo cả hai danh sách và $otherChanges)
     */
    public static function between(array $previous, array $next, bool $otherChanges): ?self
    {
        $before = self::byId($previous);
        $after = self::byId($next);

        if (array_diff_key($before, $after) !== []) {
            return self::Major;
        }
        foreach (array_intersect_key($after, $before) as $id => $question) {
            foreach (self::SCORING_FIELDS as $field) {
                // So bằng JCS: câu hỏi đọc từ DB và từ package có thể khác thứ tự key.
                if (CanonicalJson::encode($question[$field] ?? null) !== CanonicalJson::encode($before[$id][$field] ?? null)) {
                    return self::Major;
                }
            }
        }
        if (array_diff_key($after, $before) !== []) {
            return self::Minor;
        }
        $unchanged = ! $otherChanges && CanonicalJson::encode($previous) === CanonicalJson::encode($next);

        return $unchanged ? null : self::Patch;
    }

    /**
     * @param  list<array<string, mixed>>  $questions
     * @return array<string, array<string, mixed>>
     */
    private static function byId(array $questions): array
    {
        $indexed = [];
        foreach ($questions as $question) {
            $indexed[(string) $question['question_id']] = $question;
        }

        return $indexed;
    }
}
