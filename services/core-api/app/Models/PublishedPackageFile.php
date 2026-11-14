<?php

declare(strict_types=1);

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use LogicException;

/**
 * Một file trong manifest của version đã publish; byte nằm trong blob store theo sha256.
 *
 * @property int $id
 * @property string $published_version_id
 * @property string $path
 * @property string $role
 * @property string|null $asset_id
 * @property string $media_type
 * @property int $size_bytes
 * @property string $sha256
 */
class PublishedPackageFile extends Model
{
    public $timestamps = false;

    protected $fillable = ['published_version_id', 'path', 'role', 'asset_id', 'media_type', 'size_bytes', 'sha256'];

    protected static function booted(): void
    {
        static::updating(fn () => throw new LogicException('Published package files are immutable'));
    }

    /** @return array<string, string> */
    protected function casts(): array
    {
        return ['size_bytes' => 'integer'];
    }
}
