<?php

declare(strict_types=1);

namespace App\Models;

use Carbon\CarbonImmutable;
use Illuminate\Database\Eloquent\Concerns\HasUlids;
use Illuminate\Database\Eloquent\Model;

/**
 * Ảnh đã qua kiểm tra định dạng/kích thước, thuộc một game pack.
 *
 * @property string $id
 * @property string $game_pack_id
 * @property string $media_type
 * @property int $size_bytes
 * @property string $sha256
 * @property int $width
 * @property int $height
 * @property string $storage_path
 * @property CarbonImmutable $created_at
 */
class CatalogAsset extends Model
{
    use HasUlids;

    public $timestamps = false;

    protected $fillable = ['game_pack_id', 'media_type', 'size_bytes', 'sha256', 'width', 'height', 'storage_path', 'created_at'];

    /** @return array<string, string> */
    protected function casts(): array
    {
        return ['size_bytes' => 'integer', 'width' => 'integer', 'height' => 'integer', 'created_at' => 'immutable_datetime'];
    }
}
