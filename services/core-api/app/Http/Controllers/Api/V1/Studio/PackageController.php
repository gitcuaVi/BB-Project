<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Studio;

use App\Entitlements\AccessTier;
use App\Entitlements\EntitlementResolver;
use App\Http\Controllers\Controller;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Http\Middleware\AuthenticateBearer;
use App\Models\Device;
use App\Models\PublishedPackageFile;
use App\Models\PublishedVersion;
use App\Models\User;
use App\Publishing\PackageBlobStore;
use App\Sync\ByteRange;
use Illuminate\Http\Request;
use Illuminate\Http\Response;
use LogicException;
use Symfony\Component\HttpFoundation\Response as HttpResponse;

/**
 * Tải manifest và file của version đã publish (cloud-core.v1, scope studio.package.download).
 * Byte immutable nên cache vĩnh viễn; version revoked không còn được phục vụ; version premium chỉ
 * phục vụ khi tài khoản của device có quyền (server tự kiểm, không tin client).
 */
final class PackageController extends Controller
{
    private const IMMUTABLE_CACHE = 'private, max-age=31536000, immutable';

    public function __construct(
        private readonly PackageBlobStore $blobs,
        private readonly EntitlementResolver $entitlements,
    ) {}

    public function manifest(Request $request, string $packageId): Response
    {
        $version = $this->downloadable($request, $packageId);

        return new Response($this->blobs->get($version->manifest_sha256), 200, [
            'Content-Type' => 'application/json',
            'ETag' => "\"{$version->manifest_sha256}\"",
            'Cache-Control' => self::IMMUTABLE_CACHE,
        ]);
    }

    public function file(Request $request, string $packageId, string $sha256): HttpResponse
    {
        $version = $this->downloadable($request, $packageId);
        $file = PublishedPackageFile::query()->where('published_version_id', $version->id)->where('sha256', $sha256)->first()
            ?? throw new CloudApiException(CloudErrorCode::PackageFileNotFound);
        $etag = "\"{$file->sha256}\"";
        $headers = ['Content-Type' => 'application/octet-stream', 'ETag' => $etag, 'Accept-Ranges' => 'bytes', 'Cache-Control' => self::IMMUTABLE_CACHE];

        try {
            $range = ByteRange::from($request->header('Range'), $request->header('If-Range'), $etag, $file->size_bytes);
        } catch (CloudApiException $exception) {
            $response = $exception->toResponse($request);
            $response->headers->set('Content-Range', "bytes */{$file->size_bytes}");

            return $response;
        }

        $bytes = $this->blobs->get($file->sha256);
        if ($range === null) {
            return new Response($bytes, 200, $headers);
        }

        return new Response(substr($bytes, $range->start, $range->length()), 206, [...$headers, 'Content-Range' => $range->contentRange($file->size_bytes)]);
    }

    private function downloadable(Request $request, string $packageId): PublishedVersion
    {
        $version = PublishedVersion::query()->find($packageId);
        if (! $version instanceof PublishedVersion || ! $version->status->isDownloadable()) {
            throw new CloudApiException(CloudErrorCode::PackageNotFound);
        }
        if ($version->access_tier !== AccessTier::Free && ! $this->entitlements->resolve(self::owner($request))->canUseGamePack($version->game_pack_id, $version->access_tier)) {
            throw new CloudApiException(CloudErrorCode::EntitlementRequired);
        }

        return $version;
    }

    private static function owner(Request $request): User
    {
        $device = $request->attributes->get(AuthenticateBearer::DEVICE);
        if (! $device instanceof Device) {
            throw new LogicException('auth.bearer:device must run before this controller');
        }

        return User::query()->whereKey($device->user_id)->sole();
    }
}
