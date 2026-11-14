<?php

declare(strict_types=1);

namespace App\Catalog;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\GamePack;

/**
 * Quy tắc authoring mà JSON Schema không diễn đạt được (schema đã kiểm hình dạng, đáp án không
 * rỗng/đã trim, choices theo loại câu hỏi).
 */
final class QuestionRules
{
    /** @param  array<string, mixed>  $question  field của câu hỏi (không có question_id) */
    public function check(array $question, GamePack $pack): void
    {
        $type = $question['question_type'];
        $pattern = $question['display_pattern'] ?? null;
        if (is_string($pattern)) {
            if (! in_array($type, ['exact_word', 'image_word'], true)) {
                throw new CloudApiException(CloudErrorCode::QuestionInvalid, 'display_pattern is only for exact_word and image_word');
            }
            $mismatch = DisplayPattern::mismatch((string) $question['answer'], $pattern);
            if ($mismatch !== null) {
                throw new CloudApiException(CloudErrorCode::QuestionInvalid, $mismatch);
            }
        }

        if ($type === 'multiple_choice') {
            $keys = array_column($question['choices'], 'choice_key');
            if (count($keys) !== count(array_unique($keys))) {
                throw new CloudApiException(CloudErrorCode::QuestionInvalid, 'choice_key values must be unique');
            }
            if (! in_array($question['answer'], $keys, true)) {
                throw new CloudApiException(CloudErrorCode::QuestionInvalid, 'answer must be one of the choice keys');
            }
        }

        $assetId = $question['image_asset_id'] ?? null;
        if (is_string($assetId) && ! $pack->assets()->whereKey($assetId)->exists()) {
            throw new CloudApiException(CloudErrorCode::QuestionInvalid, 'image_asset_id must reference an image uploaded to this game pack');
        }
    }
}
