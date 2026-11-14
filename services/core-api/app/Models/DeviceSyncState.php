<?php

declare(strict_types=1);

namespace App\Models;

use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Model;

/**
 * Change cuối cùng mà device đã commit (suy ra từ cursor nó gửi lên) và lần sync gần nhất.
 *
 * @property string $device_id
 * @property int $acknowledged_sequence
 * @property string $studio_version
 * @property CarbonImmutable $last_synced_at
 */
class DeviceSyncState extends Model
{
    protected $primaryKey = 'device_id';

    protected $keyType = 'string';

    public $incrementing = false;

    public $timestamps = false;

    protected $dateFormat = 'Y-m-d H:i:s.v';

    protected $fillable = ['device_id', 'acknowledged_sequence', 'studio_version', 'last_synced_at'];

    /** @return array<string, string> */
    protected function casts(): array
    {
        return ['acknowledged_sequence' => 'integer', 'last_synced_at' => 'immutable_datetime'];
    }
}
