<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Catalog;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Http\Middleware\AuthenticateBearer;
use App\Models\PublishedVersion;
use App\Models\User;
use App\Publishing\PublishedVersionPresenter;
use App\Publishing\Publisher;
use App\Publishing\PublishOutcome;
use App\Publishing\SemanticVersion;
use App\Sync\ChangeType;
use App\Sync\VersionLifecycle;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

/** Publish, đọc version immutable và rollback bằng republish (catalog-published-version-*). */
final class PublishingController extends CatalogController
{
    public function publish(Request $request, string $gamePackId, Publisher $publisher): JsonResponse
    {
        $body = $this->body($request, 'catalog-publish-request');
        $outcome = $publisher->publish(self::gamePack($gamePackId), $body->minimum_studio_version ?? null, self::userId($request));

        return $this->outcomeResponse($request, $outcome, 'catalog_version_published');
    }

    public function republish(Request $request, string $gamePackId, string $gamePackVersion, Publisher $publisher): JsonResponse
    {
        $body = $this->body($request, 'catalog-publish-request');
        $pack = self::gamePack($gamePackId);
        $outcome = $publisher->republish($pack, self::version($pack->id, $gamePackVersion), $body->minimum_studio_version ?? null, self::userId($request));

        return $this->outcomeResponse($request, $outcome, 'catalog_version_republished');
    }

    public function index(string $gamePackId): JsonResponse
    {
        $pack = self::gamePack($gamePackId);
        $versions = PublishedVersion::query()->where('game_pack_id', $pack->id)->newestFirst()->limit(1000)->get();

        return new JsonResponse(['schema_version' => 1, 'game_pack_id' => $pack->id, 'versions' => $versions->map(PublishedVersionPresenter::version(...))->values()]);
    }

    public function show(string $gamePackId, string $gamePackVersion, Publisher $publisher): JsonResponse
    {
        $version = self::version(self::gamePack($gamePackId)->id, $gamePackVersion);

        return new JsonResponse(['schema_version' => 1, 'published_version' => PublishedVersionPresenter::version($version), 'manifest' => $publisher->manifestOf($version)]);
    }

    public function deprecate(Request $request, string $gamePackId, string $gamePackVersion, VersionLifecycle $lifecycle, Publisher $publisher): JsonResponse
    {
        return $this->advance($request, $gamePackId, $gamePackVersion, ChangeType::Deprecated, $lifecycle, $publisher);
    }

    public function revoke(Request $request, string $gamePackId, string $gamePackVersion, VersionLifecycle $lifecycle, Publisher $publisher): JsonResponse
    {
        return $this->advance($request, $gamePackId, $gamePackVersion, ChangeType::Revoked, $lifecycle, $publisher);
    }

    private function advance(Request $request, string $gamePackId, string $gamePackVersion, ChangeType $change, VersionLifecycle $lifecycle, Publisher $publisher): JsonResponse
    {
        $version = self::version(self::gamePack($gamePackId)->id, $gamePackVersion);
        if ($lifecycle->advance($version, $change)) {
            $this->recordChange($request, 'catalog_version_'.$version->status->value, 'published_version', $version->id);
        }

        return new JsonResponse(['schema_version' => 1, 'published_version' => PublishedVersionPresenter::version($version), 'manifest' => $publisher->manifestOf($version)]);
    }

    private function outcomeResponse(Request $request, PublishOutcome $outcome, string $auditAction): JsonResponse
    {
        if ($outcome->isNewVersion) {
            $this->recordChange($request, $auditAction, 'published_version', $outcome->version->id);
        }
        $body = ['schema_version' => 1, 'published_version' => PublishedVersionPresenter::version($outcome->version), 'manifest' => $outcome->manifest];

        return new JsonResponse($body, $outcome->isNewVersion ? 201 : 200);
    }

    private static function version(string $gamePackId, string $gamePackVersion): PublishedVersion
    {
        if (! SemanticVersion::isValid($gamePackVersion)) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'game_pack_version must be MAJOR.MINOR.PATCH');
        }

        return PublishedVersion::query()->where('game_pack_id', $gamePackId)->where('game_pack_version', $gamePackVersion)->first()
            ?? throw new CloudApiException(CloudErrorCode::CatalogItemNotFound);
    }

    private static function userId(Request $request): ?string
    {
        $user = $request->attributes->get(AuthenticateBearer::USER);

        return $user instanceof User ? $user->id : null;
    }
}
