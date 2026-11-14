<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Catalog;

use App\Catalog\CatalogAuthoring;
use App\Catalog\CatalogPresenter;
use App\Models\Question;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\Response;

final class QuestionController extends CatalogController
{
    public function index(string $gamePackId): JsonResponse
    {
        $pack = self::gamePack($gamePackId);

        return new JsonResponse([
            'schema_version' => 1,
            'game_pack_id' => $pack->id,
            'entries' => $pack->questions()->get()->map(fn (Question $question) => CatalogPresenter::questionEntry($question))->values(),
        ]);
    }

    public function store(Request $request, string $gamePackId, CatalogAuthoring $authoring): JsonResponse
    {
        $pack = self::gamePack($gamePackId);
        $body = $this->body($request, 'catalog-question-write-request');
        $question = $authoring->createQuestion($pack, self::toArray($body->question), $body->position ?? null);
        $this->recordChange($request, 'catalog_question_created', 'question', $question->id);

        return new JsonResponse(['schema_version' => 1, 'entry' => CatalogPresenter::questionEntry($question)], 201);
    }

    public function update(Request $request, string $questionId, CatalogAuthoring $authoring): JsonResponse
    {
        $question = self::question($questionId);
        $pack = self::gamePack($question->game_pack_id);
        $body = $this->body($request, 'catalog-question-write-request');
        $question = $authoring->updateQuestion($question, $pack, self::toArray($body->question), $body->position ?? null);
        $this->recordChange($request, 'catalog_question_updated', 'question', $question->id);

        return new JsonResponse(['schema_version' => 1, 'entry' => CatalogPresenter::questionEntry($question)]);
    }

    public function destroy(Request $request, string $questionId, CatalogAuthoring $authoring): Response
    {
        $question = self::question($questionId);
        $authoring->deleteQuestion($question, self::gamePack($question->game_pack_id));
        $this->recordChange($request, 'catalog_question_deleted', 'question', $questionId);

        return response()->noContent();
    }
}
