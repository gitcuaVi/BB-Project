<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Catalog;

use App\Catalog\CatalogPresenter;
use App\Models\Category;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

final class CategoryController extends CatalogController
{
    public function index(): JsonResponse
    {
        $categories = Category::query()->withCount('gamePacks')->orderBy('title')->limit(500)->get();

        return new JsonResponse(['schema_version' => 1, 'categories' => $categories->map(CatalogPresenter::category(...))->values()]);
    }

    public function store(Request $request): JsonResponse
    {
        $body = $this->body($request, 'catalog-category-write-request');
        $category = Category::create(['title' => $body->title, 'description' => $body->description ?? null]);
        $this->recordChange($request, 'catalog_category_created', 'category', $category->id);

        return new JsonResponse(['schema_version' => 1, 'category' => CatalogPresenter::category($category)], 201);
    }

    public function update(Request $request, string $categoryId): JsonResponse
    {
        $category = self::category($categoryId);
        $body = $this->body($request, 'catalog-category-write-request');
        $category->fill(['title' => $body->title, 'description' => $body->description ?? null])->save();
        $this->recordChange($request, 'catalog_category_updated', 'category', $category->id);

        return new JsonResponse(['schema_version' => 1, 'category' => CatalogPresenter::category($category)]);
    }
}
