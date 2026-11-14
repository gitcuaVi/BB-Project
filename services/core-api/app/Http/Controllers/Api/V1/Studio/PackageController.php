<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Studio;

use App\Http\Controllers\Controller;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\PublishedPackageFile;
use App\Models\PublishedVersion;
use App\Publishing\PackageBlobStore;
use App\Sync\ByteRange;
use Illuminate\Http\Request;
use Illuminate\Http\Response;
use Symfony\Component\HttpFoundation\Response as HttpResponse;

/**
 * Tải manifest và file của version đã publish (cloud-core.v1, scope studio.package.download).
 * Byte immutable nên cache vĩnh viễn; version revoked không còn được phục vụ.
 */
final class PackageController extends Controller
{
    private const IMMUTABLE_CACHE = 'private, max-age=31536000, immutable';

    public function __construct(private readonly PackageBlobStore $blobs) {}

    public function manifest(string $packageId): Response
    {
        $version = self::downloadable($packageId);

        return new Response($this->blobs->get($version->manifest_sha256), 200, [
            'Content-Type' => 'application/json',
            'ETag' => "\"{$version->manifest_sha256}\"",
            'Cache-Control' => self::IMMUTABLE_CACHE,
        ]);
    }

    public function file(Request $request, string $packageId, string $sha256): HttpResponse
    {
        $version = self::downloadable($packageId);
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

    private static function downloadable(string $packageId): PublishedVersion
    {
        $version = PublishedVersion::query()->find($packageId);
        if (! $version instanceof PublishedVersion || ! $version->status->isDownloadable()) {
            throw new CloudApiException(CloudErrorCode::PackageNotFound);
        }

        return $version;
    }
}
