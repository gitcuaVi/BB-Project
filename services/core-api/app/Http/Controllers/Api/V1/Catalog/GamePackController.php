<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Catalog;

use App\Catalog\CatalogAuthoring;
use App\Catalog\CatalogPresenter;
use App\Catalog\GamePackStatus;
use App\Catalog\PreviewBuilder;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\GamePack;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\UploadedFile;

final class GamePackController extends CatalogController
{
    public function index(Request $request): JsonResponse
    {
        $query = GamePack::query()->withCount('questions')->orderByDesc('updated_at')->limit(500);
        $categoryId = $request->query('category_id');
        if (is_string($categoryId) && $categoryId !== '') {
            $query->where('category_id', $categoryId);
        }

        return new JsonResponse(['schema_version' => 1, 'game_packs' => $query->get()->map(CatalogPresenter::gamePack(...))->values()]);
    }

    public function show(string $gamePackId): JsonResponse
    {
        return self::packResponse(self::gamePack($gamePackId));
    }

    public function store(Request $request): JsonResponse
    {
        $body = $this->body($request, 'catalog-game-pack-write-request');
        $category = self::category($body->category_id);
        $pack = GamePack::create(['category_id' => $category->id, 'title' => $body->title, 'description' => $body->description ?? null, 'access_tier' => $body->access_tier ?? 'free', 'status' => GamePackStatus::Draft]);
        $this->recordChange($request, 'catalog_game_pack_created', 'game_pack', $pack->id);

        return self::packResponse($pack, 201);
    }

    public function update(Request $request, string $gamePackId, CatalogAuthoring $authoring): JsonResponse
    {
        $pack = self::gamePack($gamePackId);
        $body = $this->body($request, 'catalog-game-pack-write-request');
        $authoring->ensureEditable($pack);
        $category = self::category($body->category_id);
        $pack->fill(['category_id' => $category->id, 'title' => $body->title, 'description' => $body->description ?? null, 'access_tier' => $body->access_tier ?? 'free'])->save();
        $this->recordChange($request, 'catalog_game_pack_updated', 'game_pack', $pack->id);

        return self::packResponse($pack);
    }

    public function archive(Request $request, string $gamePackId): JsonResponse
    {
        $pack = self::gamePack($gamePackId);
        if ($pack->status !== GamePackStatus::Archived) {
            $pack->forceFill(['status' => GamePackStatus::Archived])->save();
            $this->recordChange($request, 'catalog_game_pack_archived', 'game_pack', $pack->id);
        }

        return self::packResponse($pack);
    }

    public function preview(string $gamePackId, PreviewBuilder $preview): JsonResponse
    {
        return new JsonResponse($preview->build(self::gamePack($gamePackId)));
    }

    public function uploadAsset(Request $request, string $gamePackId, CatalogAuthoring $authoring): JsonResponse
    {
        $pack = self::gamePack($gamePackId);
        $file = $request->file('file');
        if (! $file instanceof UploadedFile || ! $file->isValid()) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'multipart field "file" is required');
        }
        $asset = $authoring->storeAsset($pack, $file);
        $this->recordChange($request, 'catalog_asset_uploaded', 'asset', $asset->id);

        return new JsonResponse(['schema_version' => 1, 'asset' => CatalogPresenter::asset($asset)], 201);
    }

    private static function packResponse(GamePack $pack, int $status = 200): JsonResponse
    {
        return new JsonResponse(['schema_version' => 1, 'game_pack' => CatalogPresenter::gamePack($pack->loadCount('questions'))], $status);
    }
}
