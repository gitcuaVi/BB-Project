<?php

declare(strict_types=1);

namespace App\Catalog\Import;

use App\Catalog\DisplayPattern;
use App\Contracts\ContractValidator;

/**
 * Một dòng bảng tính → field của câu hỏi theo catalog-question-write-request. Kiểm riêng từng ô để
 * giải thích bằng lời của người soạn; contract vẫn là lần kiểm cuối.
 */
final class QuestionRowReader
{
    public const COLUMNS = ['câu hỏi', 'đáp án', 'gợi ý', 'loại', 'a', 'b', 'c', 'd', 'giây', 'điểm', 'độ khó', 'chủ đề', 'giải thích', 'bật'];

    private const TYPES = ['chữ' => 'exact_word', 'trắc nghiệm' => 'multiple_choice', 'số' => 'exact_number'];

    private const DIFFICULTIES = ['dễ' => 'easy', 'thường' => 'normal', 'khó' => 'hard'];

    private const SWITCHES = ['có' => true, 'không' => false];

    private const MAX_LENGTHS = ['câu hỏi' => 300, 'đáp án' => 100, 'chủ đề' => 80, 'giải thích' => 300, 'a' => 120, 'b' => 120, 'c' => 120, 'd' => 120];

    private const NUMBER_PATTERN = '/^-?(0|[1-9][0-9]{0,14})(\.[0-9]{1,6})?$/D';

    private const DEFAULT_SECONDS = 10;

    private const DEFAULT_SCORE = 100;

    public function __construct(private readonly ContractValidator $contracts) {}

    /**
     * @param  array<string, string>  $cells  tên cột → chữ đã làm sạch
     * @return array<string, mixed>
     */
    public function read(array $cells): array
    {
        $cells += array_fill_keys(self::COLUMNS, '');
        $choices = self::choices($cells);
        $type = $cells['loại'] === ''
            ? ($choices === [] ? 'exact_word' : 'multiple_choice')
            : self::TYPES[CellText::key($cells['loại'])] ?? null;
        $answer = $type === 'multiple_choice' ? mb_strtoupper($cells['đáp án']) : $cells['đáp án'];
        $seconds = self::integer($cells['giây'], self::DEFAULT_SECONDS, 3, 120);
        $score = self::integer($cells['điểm'], self::DEFAULT_SCORE, 1, 10000);
        $difficulty = self::DIFFICULTIES[$cells['độ khó'] === '' ? 'thường' : CellText::key($cells['độ khó'])] ?? null;
        $isEnabled = self::SWITCHES[$cells['bật'] === '' ? 'có' : CellText::key($cells['bật'])] ?? null;

        $problems = array_values(array_filter([
            $cells['câu hỏi'] === '' ? 'thiếu câu hỏi' : null,
            ...self::tooLong($cells),
            $type === null ? "loại \"{$cells['loại']}\" không có; dùng chữ, trắc nghiệm hoặc số (câu hỏi ảnh chưa nhập được bằng CSV)" : self::answerProblem($type, $answer, $choices),
            $type === null ? null : self::hintProblem($type, $answer, $cells['gợi ý']),
            $seconds === null ? 'giây phải là số nguyên từ 3 đến 120' : null,
            $score === null ? 'điểm phải là số nguyên từ 1 đến 10000' : null,
            $difficulty === null ? 'độ khó phải là dễ, thường hoặc khó' : null,
            $isEnabled === null ? 'bật phải là có hoặc không' : null,
        ]));
        if ($problems !== []) {
            throw new QuestionImportException($problems);
        }

        return $this->checkedByContract([
            'question_type' => $type,
            'prompt' => $cells['câu hỏi'],
            'answer' => $answer,
            ...array_filter(['display_pattern' => $cells['gợi ý'], 'topic' => $cells['chủ đề'], 'explanation' => $cells['giải thích']], fn (string $text): bool => $text !== ''),
            ...($choices === [] ? [] : ['choices' => $choices]),
            'duration_ms' => $seconds * 1000,
            'base_score' => $score,
            'difficulty' => $difficulty,
            'is_enabled' => $isEnabled,
        ]);
    }

    /**
     * @param  array<string, mixed>  $content
     * @return array<string, mixed>
     */
    private function checkedByContract(array $content): array
    {
        $request = ContractValidator::decode(json_encode(['schema_version' => 1, 'question' => $content], JSON_THROW_ON_ERROR));
        $error = $this->contracts->errorFor('catalog-question-write-request', $request);
        if ($error !== null) {
            throw new QuestionImportException(["câu hỏi không đúng định dạng ({$error})"]);
        }

        return $content;
    }

    /**
     * @param  array<string, string>  $cells
     * @return list<array{choice_key: string, label: string}>
     */
    private static function choices(array $cells): array
    {
        $labels = array_filter(array_intersect_key($cells, ['a' => 0, 'b' => 0, 'c' => 0, 'd' => 0]), fn (string $label): bool => $label !== '');
        ksort($labels);

        return array_map(fn (string $key, string $label): array => ['choice_key' => strtoupper($key), 'label' => $label], array_keys($labels), array_values($labels));
    }

    /**
     * @param  array<string, string>  $cells
     * @return list<string>
     */
    private static function tooLong(array $cells): array
    {
        $problems = [];
        foreach (self::MAX_LENGTHS as $column => $maximum) {
            if (mb_strlen($cells[$column]) > $maximum) {
                $problems[] = "{$column} dài quá {$maximum} ký tự";
            }
        }

        return $problems;
    }

    /** @param  list<array{choice_key: string, label: string}>  $choices */
    private static function answerProblem(string $type, string $answer, array $choices): ?string
    {
        $keys = array_column($choices, 'choice_key');

        return match (true) {
            $answer === '' => 'thiếu đáp án',
            // Người xem không gõ được ký tự này nên không ai trả lời đúng.
            preg_match('/[\p{Cc}\p{Cf}]/u', $answer) === 1 => 'đáp án có ký tự ẩn (thường do chép từ trang web); hãy gõ lại',
            $type !== 'multiple_choice' && $choices !== [] => 'chỉ câu trắc nghiệm mới có lựa chọn A, B, C, D',
            $type === 'multiple_choice' && count($choices) < 2 => 'câu trắc nghiệm cần ít nhất hai lựa chọn',
            $type === 'multiple_choice' && ! in_array($answer, $keys, true) => 'đáp án phải là một trong các lựa chọn đã điền: '.implode(', ', $keys),
            $type === 'exact_number' && preg_match(self::NUMBER_PATTERN, $answer) !== 1 => 'đáp án số viết như 12, -3 hoặc 1.5 (dấu chấm thập phân, không ngăn hàng nghìn)',
            default => null,
        };
    }

    private static function hintProblem(string $type, string $answer, string $hint): ?string
    {
        return match (true) {
            $hint === '' || $answer === '' => null,
            $type !== 'exact_word' => 'gợi ý chỉ dùng cho câu trả lời bằng chữ',
            DisplayPattern::mismatch($answer, $hint) !== null => "gợi ý \"{$hint}\" không khớp đáp án: mỗi ký tự một ô, ô ẩn là _, dấu cách giữ nguyên, ẩn ít nhất một ô (ví dụ LIGHTER → L_G____)",
            default => null,
        };
    }

    private static function integer(string $text, int $default, int $minimum, int $maximum): ?int
    {
        if ($text === '') {
            return $default;
        }
        $value = preg_match('/^[0-9]{1,6}$/D', $text) === 1 ? (int) $text : null;

        return $value !== null && $value >= $minimum && $value <= $maximum ? $value : null;
    }
}
