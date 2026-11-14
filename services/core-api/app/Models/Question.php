<?php

declare(strict_types=1);

namespace App\Models;

use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Concerns\HasUlids;
use Illuminate\Database\Eloquent\Model;

/**
 * Câu hỏi trong bản nháp; `content` là field của game-pack-content question trừ question_id.
 *
 * @property string $id
 * @property string $game_pack_id
 * @property int $position
 * @property string $question_type
 * @property array<string, mixed> $content
 * @property CarbonImmutable $created_at
 * @property CarbonImmutable $updated_at
 */
class Question extends Model
{
    use HasUlids;

    protected $fillable = ['game_pack_id', 'position', 'question_type', 'content'];

    /**
     * Câu hỏi đúng hình dạng game-pack-content.v1 `$defs/question`.
     *
     * @return array<string, mixed>
     */
    public function toContract(): array
    {
        return ['question_id' => $this->id, ...$this->content];
    }

    /** @return array<string, string> */
    protected function casts(): array
    {
        return ['position' => 'integer', 'content' => 'array', 'created_at' => 'immutable_datetime', 'updated_at' => 'immutable_datetime'];
    }
}
