<?php

declare(strict_types=1);

namespace App\Catalog;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\CatalogAsset;
use App\Models\GamePack;
use App\Models\Question;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Storage;

/**
 * Thao tác soạn bản nháp. Position luôn liên tục 1..n trong một game pack; mọi thay đổi chạy trong
 * transaction. Game pack đã archive không sửa được.
 */
final class CatalogAuthoring
{
    public const MAX_QUESTIONS = 500;

    public function __construct(
        private readonly QuestionRules $rules,
        private readonly AssetInspector $assets,
    ) {}

    public function ensureEditable(GamePack $pack): void
    {
        if ($pack->status !== GamePackStatus::Draft) {
            throw new CloudApiException(CloudErrorCode::GamePackArchived);
        }
    }

    /** @param  array<string, mixed>  $content */
    public function createQuestion(GamePack $pack, array $content, ?int $position): Question
    {
        $this->ensureEditable($pack);
        $this->rules->check($content, $pack);

        return DB::transaction(function () use ($pack, $content, $position) {
            self::lockDraft($pack);
            $count = $pack->questions()->count();
            if ($count >= self::MAX_QUESTIONS) {
                throw new CloudApiException(CloudErrorCode::QuestionInvalid, 'a game pack holds at most 500 questions');
            }
            $target = min($position ?? $count + 1, $count + 1);
            Question::query()->where('game_pack_id', $pack->id)->where('position', '>=', $target)->increment('position');

            return Question::create(['game_pack_id' => $pack->id, 'position' => $target, 'question_type' => $content['question_type'], 'content' => $content]);
        });
    }

    /** @param  array<string, mixed>  $content */
    public function updateQuestion(Question $question, GamePack $pack, array $content, ?int $position): Question
    {
        $this->ensureEditable($pack);
        $this->rules->check($content, $pack);

        return DB::transaction(function () use ($question, $pack, $content, $position) {
            self::lockDraft($pack);
            $question->refresh();
            if ($position !== null && $position !== $question->position) {
                $count = $pack->questions()->count();
                $target = min($position, $count);
                $siblings = Question::query()->where('game_pack_id', $pack->id)->whereKeyNot($question->id);
                if ($target < $question->position) {
                    (clone $siblings)->whereBetween('position', [$target, $question->position - 1])->increment('position');
                } else {
                    (clone $siblings)->whereBetween('position', [$question->position + 1, $target])->decrement('position');
                }
                $question->position = $target;
            }
            $question->fill(['question_type' => $content['question_type'], 'content' => $content])->save();

            return $question;
        });
    }

    public function deleteQuestion(Question $question, GamePack $pack): void
    {
        $this->ensureEditable($pack);
        DB::transaction(function () use ($question, $pack) {
            self::lockDraft($pack);
            $position = $question->refresh()->position;
            $question->delete();
            Question::query()->where('game_pack_id', $pack->id)->where('position', '>', $position)->decrement('position');
        });
    }

    /**
     * Mọi thay đổi position của một game pack chạy lần lượt, cùng khóa với Publisher. Khóa dòng game
     * pack vì PostgreSQL không cho FOR UPDATE đi với count(), và bộ rỗng không có câu hỏi nào để khóa.
     */
    private static function lockDraft(GamePack $pack): void
    {
        GamePack::query()->whereKey($pack->id)->lockForUpdate()->sole();
    }

    /** Upload lại đúng file đã có trả về asset cũ (idempotent theo sha256). */
    public function storeAsset(GamePack $pack, UploadedFile $file): CatalogAsset
    {
        $this->ensureEditable($pack);
        $bytes = (string) file_get_contents($file->getRealPath());
        $inspected = $this->assets->inspect($bytes);
        $sha256 = hash('sha256', $bytes);
        $existing = CatalogAsset::query()->where('game_pack_id', $pack->id)->where('sha256', $sha256)->first();
        if ($existing !== null) {
            return $existing;
        }
        $extension = ['image/png' => 'png', 'image/jpeg' => 'jpg', 'image/webp' => 'webp'][$inspected['media_type']];
        $path = "catalog/{$pack->id}/{$sha256}.{$extension}";
        Storage::disk('local')->put($path, $bytes);

        return CatalogAsset::create([
            'game_pack_id' => $pack->id,
            'media_type' => $inspected['media_type'],
            'size_bytes' => strlen($bytes),
            'sha256' => $sha256,
            'width' => $inspected['width'],
            'height' => $inspected['height'],
            'storage_path' => $path,
            'created_at' => now(),
        ]);
    }
}
