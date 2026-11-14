<?php

declare(strict_types=1);

namespace App\Models;

use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Model;

/**
 * Số liệu tổng hợp của một phiên (không có raw chat, tên hay platform_user_id). Xóa khi quá
 * retention; receipt giữ lại để upload lặp vẫn là duplicate.
 *
 * @property string $session_id
 * @property string $device_id
 * @property string $user_id
 * @property string $game_pack_id
 * @property string $game_pack_version
 * @property string $package_id
 * @property string $studio_version
 * @property string $final_session_state
 * @property CarbonImmutable $started_at
 * @property CarbonImmutable $ended_at
 * @property list<string> $platforms
 * @property int $participants_count
 * @property int $answers_count
 * @property int $correct_answers_count
 * @property int $rounds_count
 * @property int $scored_rounds_count
 * @property list<array<string, mixed>> $rounds
 * @property CarbonImmutable $received_at
 */
class SessionSummary extends Model
{
    protected $primaryKey = 'session_id';

    protected $keyType = 'string';

    public $incrementing = false;

    public $timestamps = false;

    protected $dateFormat = 'Y-m-d H:i:s.v';

    protected $guarded = [];

    /** @return array<string, string> */
    protected function casts(): array
    {
        return [
            'started_at' => 'immutable_datetime', 'ended_at' => 'immutable_datetime', 'received_at' => 'immutable_datetime',
            'platforms' => 'array', 'rounds' => 'array',
            'participants_count' => 'integer', 'answers_count' => 'integer', 'correct_answers_count' => 'integer',
            'rounds_count' => 'integer', 'scored_rounds_count' => 'integer',
        ];
    }
}
