<?php

declare(strict_types=1);

namespace App\Publishing;

use App\Catalog\GamePackStatus;
use App\Catalog\PreviewBuilder;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\CatalogAsset;
use App\Models\GamePack;
use App\Models\PublishedPackageFile;
use App\Models\PublishedVersion;
use App\Models\Question;
use App\Sync\ChangeFeed;
use App\Sync\ChangeType;
use App\Sync\PackageStatus;
use Carbon\CarbonImmutable;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Storage;
use Illuminate\Support\Str;

/**
 * Publish bản nháp hoặc republish (rollback) một version cũ thành version mới immutable. Server
 * tự tính version theo VersionBump; nội dung trùng version mới nhất thì trả lại version đó
 * (idempotent). Số version cấp tuần tự dưới khóa game pack + unique (game_pack_id, version).
 */
final class Publisher
{
    public function __construct(
        private readonly PreviewBuilder $preview,
        private readonly PackageBuilder $builder,
        private readonly PackageBlobStore $blobs,
        private readonly ChangeFeed $feed,
        private readonly string $minimumStudioFloor,
    ) {}

    public function publish(GamePack $pack, ?string $minimumStudioVersion, ?string $userId): PublishOutcome
    {
        return DB::transaction(function () use ($pack, $minimumStudioVersion, $userId): PublishOutcome {
            // Đọc bản nháp sau khi khóa: nếu đọc trước, một lần publish phải chờ sẽ phát hành nội dung
            // cũ thành version mới nhất.
            self::lockDraft($pack);
            $blocking = array_values(array_filter($this->preview->build($pack)['issues'], fn (array $issue) => $issue['severity'] === 'blocking'));
            if ($blocking !== []) {
                throw new CloudApiException(CloudErrorCode::GamePackNotPublishable, 'preview has blocking issues: '.implode(', ', array_column($blocking, 'code')));
            }

            return $this->release($pack, $this->draftContent($pack), $this->minimumStudio($minimumStudioVersion, null), $userId, null);
        });
    }

    public function republish(GamePack $pack, PublishedVersion $source, ?string $minimumStudioVersion, ?string $userId): PublishOutcome
    {
        return DB::transaction(function () use ($pack, $source, $minimumStudioVersion, $userId): PublishOutcome {
            self::lockDraft($pack);

            return $this->release($pack, $this->versionContent($source), $this->minimumStudio($minimumStudioVersion, $source->minimum_studio_version), $userId, $source->game_pack_version);
        });
    }

    /** @return list<array<string, mixed>> câu hỏi trong questions.json của một version */
    public function questionsOf(PublishedVersion $version): array
    {
        $file = $version->files()->where('role', 'questions')->sole();
        $content = json_decode($this->blobs->get($file->sha256), true, 64, JSON_THROW_ON_ERROR);

        return array_values($content['questions']);
    }

    /** @return array<string, mixed> manifest đã ký, đúng byte đã lưu */
    public function manifestOf(PublishedVersion $version): array
    {
        return json_decode($this->blobs->get($version->manifest_sha256), true, 64, JSON_THROW_ON_ERROR);
    }

    /** Gọi trong transaction, sau lockDraft. */
    private function release(GamePack $pack, ReleaseContent $content, string $minimumStudio, ?string $userId, ?string $republishedFrom): PublishOutcome
    {
        $latest = PublishedVersion::query()->where('game_pack_id', $pack->id)->newestFirst()->first();

        if ($latest === null) {
            [$bump, $version] = [VersionBump::Initial, SemanticVersion::initial()];
        } else {
            $otherChanges = $latest->content_fingerprint !== $content->fingerprint() || $latest->minimum_studio_version !== $minimumStudio;
            $bump = VersionBump::between($this->questionsOf($latest), $content->questions, $otherChanges);
            if ($bump === null) {
                return new PublishOutcome($latest, $this->manifestOf($latest), false);
            }
            $version = SemanticVersion::parse($latest->game_pack_version)->bump($bump);
        }

        $publishedAt = CarbonImmutable::now('UTC');
        $identity = new PackageIdentity(strtolower((string) Str::ulid()), $pack->id, $version);
        $package = $this->builder->build($content, $identity, $publishedAt, $minimumStudio);
        $record = $this->store($identity, $content, $package, $bump, $republishedFrom, $minimumStudio, $userId, $publishedAt);
        $this->feed->record($record, ChangeType::Published, $publishedAt);
        $pack->forceFill(['latest_published_version' => (string) $version])->save();

        return new PublishOutcome($record, $package->manifest, true);
    }

    private function store(PackageIdentity $identity, ReleaseContent $content, BuiltPackage $package, VersionBump $bump, ?string $republishedFrom, string $minimumStudio, ?string $userId, CarbonImmutable $publishedAt): PublishedVersion
    {
        $record = PublishedVersion::create([
            'id' => $identity->packageId,
            'game_pack_id' => $identity->gamePackId,
            'game_pack_version' => (string) $identity->version,
            'version_major' => $identity->version->major,
            'version_minor' => $identity->version->minor,
            'version_patch' => $identity->version->patch,
            'version_bump' => $bump,
            'republished_from_version' => $republishedFrom,
            'status' => PackageStatus::Available,
            'title' => $content->title,
            'category_id' => $content->categoryId,
            'category_title' => $content->categoryTitle,
            'access_tier' => $content->accessTier,
            'minimum_studio_version' => $minimumStudio,
            'question_count' => count($content->questions),
            'total_size_bytes' => $package->manifest['total_size_bytes'],
            'manifest_sha256' => $package->manifestSha256,
            'manifest_size_bytes' => $package->manifestSizeBytes,
            'content_fingerprint' => $content->fingerprint(),
            'published_by' => $userId,
            'published_at' => $publishedAt,
        ]);
        foreach ($package->files as $file) {
            PublishedPackageFile::create(['published_version_id' => $record->id, 'asset_id' => null, ...$file]);
        }

        return $record;
    }

    private function draftContent(GamePack $pack): ReleaseContent
    {
        $questions = array_values($pack->questions()->get()->map(fn (Question $question) => $question->toContract())->all());
        $assetIds = array_values(array_unique(array_filter(array_column($questions, 'image_asset_id'))));
        sort($assetIds);
        $category = $pack->category()->sole();

        return new ReleaseContent($pack->title, $category->id, $category->title, $questions, array_map(fn (string $id) => $this->draftImage($pack, $id), $assetIds), $pack->access_tier);
    }

    /** @return array{asset_id: string, media_type: string, size_bytes: int, sha256: string} */
    private function draftImage(GamePack $pack, string $assetId): array
    {
        $asset = CatalogAsset::query()->where('game_pack_id', $pack->id)->find($assetId);
        $bytes = $asset === null ? null : Storage::disk('local')->get($asset->storage_path);
        if ($asset === null || $bytes === null || hash('sha256', $bytes) !== $asset->sha256) {
            throw new CloudApiException(CloudErrorCode::GamePackNotPublishable, "image file of asset {$assetId} is missing or corrupt");
        }

        return ['asset_id' => $asset->id, 'media_type' => $asset->media_type, 'size_bytes' => strlen($bytes), 'sha256' => $this->blobs->put($bytes)];
    }

    private function versionContent(PublishedVersion $source): ReleaseContent
    {
        $images = $source->files()->where('role', 'image')->orderBy('asset_id')->get()->map(fn (PublishedPackageFile $file) => [
            'asset_id' => (string) $file->asset_id,
            'media_type' => $file->media_type,
            'size_bytes' => $file->size_bytes,
            'sha256' => $file->sha256,
        ]);

        return new ReleaseContent($source->title, $source->category_id, $source->category_title, $this->questionsOf($source), array_values($images->all()), $source->access_tier);
    }

    private function minimumStudio(?string $requested, ?string $sourceMinimum): string
    {
        $floor = SemanticVersion::parse($this->minimumStudioFloor);
        if ($requested !== null) {
            if (SemanticVersion::parse($requested)->compare($floor) < 0) {
                throw new CloudApiException(CloudErrorCode::InvalidRequest, "minimum_studio_version must be at least {$floor}");
            }

            return $requested;
        }
        if ($sourceMinimum !== null && SemanticVersion::parse($sourceMinimum)->compare($floor) > 0) {
            return $sourceMinimum;
        }

        return (string) $floor;
    }

    /** Khóa game pack (cùng khóa với CatalogAuthoring) và nạp lại trạng thái, tiêu đề mới nhất. */
    private static function lockDraft(GamePack $pack): void
    {
        $locked = GamePack::query()->whereKey($pack->id)->lockForUpdate()->sole();
        $pack->setRawAttributes($locked->getAttributes(), true);
        if ($pack->status !== GamePackStatus::Draft) {
            throw new CloudApiException(CloudErrorCode::GamePackArchived);
        }
    }
}
