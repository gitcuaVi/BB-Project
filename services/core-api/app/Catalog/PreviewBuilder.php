<?php

declare(strict_types=1);

namespace App\Catalog;

use App\Models\GamePack;
use App\Models\Question;
use Normalizer;

/**
 * Kiểm bản nháp trước khi publish. Blocking: không có câu nào bật, ảnh câu hỏi không còn trong
 * game pack. Warning (vẫn publish được): trùng prompt hoặc trùng đáp án chữ.
 */
final class PreviewBuilder
{
    /** @return array<string, mixed> catalog-game-pack-preview-response */
    public function build(GamePack $pack): array
    {
        /** @var list<Question> $questions */
        $questions = $pack->questions()->get()->all();
        $enabled = array_values(array_filter($questions, fn (Question $question) => ($question->content['is_enabled'] ?? false) === true));
        $assetIds = $pack->assets()->pluck('id')->all();

        $issues = [];
        if ($enabled === []) {
            $issues[] = ['severity' => 'blocking', 'code' => 'no_enabled_questions', 'question_ids' => []];
        }
        $missingImages = array_values(array_map(
            fn (Question $question) => $question->id,
            array_filter($questions, fn (Question $question) => isset($question->content['image_asset_id']) && ! in_array($question->content['image_asset_id'], $assetIds, true)),
        ));
        if ($missingImages !== []) {
            $issues[] = ['severity' => 'blocking', 'code' => 'image_asset_missing', 'question_ids' => $missingImages];
        }
        foreach (self::duplicates($questions, fn (Question $question) => (string) $question->content['prompt']) as $group) {
            $issues[] = ['severity' => 'warning', 'code' => 'duplicate_prompt', 'question_ids' => $group];
        }
        $wordQuestions = array_filter($questions, fn (Question $question) => in_array($question->question_type, ['exact_word', 'image_word'], true));
        foreach (self::duplicates($wordQuestions, fn (Question $question) => (string) $question->content['answer']) as $group) {
            $issues[] = ['severity' => 'warning', 'code' => 'duplicate_answer', 'question_ids' => $group];
        }

        return [
            'schema_version' => 1,
            'game_pack_id' => $pack->id,
            'question_count' => count($questions),
            'enabled_question_count' => count($enabled),
            'is_publishable' => array_filter($issues, fn (array $issue) => $issue['severity'] === 'blocking') === [],
            'issues' => $issues,
        ];
    }

    /**
     * Nhóm câu hỏi có cùng khóa sau khi chuẩn hóa (NFC, trim, gộp khoảng trắng, chữ thường).
     *
     * @param  array<int, Question>  $questions
     * @param  callable(Question): string  $key
     * @return list<list<string>>
     */
    private static function duplicates(array $questions, callable $key): array
    {
        $groups = [];
        foreach ($questions as $question) {
            $normalized = Normalizer::normalize($key($question), Normalizer::FORM_C);
            $groups[mb_strtolower((string) preg_replace('/\s+/u', ' ', trim($normalized === false ? $key($question) : $normalized)))][] = $question->id;
        }

        return array_values(array_filter($groups, fn (array $ids) => count($ids) > 1));
    }
}
