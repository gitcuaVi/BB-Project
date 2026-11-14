<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Catalog;

use App\Contracts\ContractValidator;
use App\Http\Controllers\Api\ContractRequests;
use App\Http\Controllers\Controller;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Http\Errors\RequestId;
use App\Http\Middleware\AuthenticateBearer;
use App\Identity\AuditLogger;
use App\Identity\TokenSubject;
use App\Models\Category;
use App\Models\GamePack;
use App\Models\Question;
use App\Models\User;
use Illuminate\Http\Request;
use stdClass;

/** Phần chung của controller catalog: body theo contract, tìm bản ghi, audit. */
abstract class CatalogController extends Controller
{
    use ContractRequests;

    public function __construct(
        protected readonly ContractValidator $contracts,
        protected readonly AuditLogger $audit,
    ) {}

    protected function body(Request $request, string $contract): stdClass
    {
        return $this->contractBody($request, $this->contracts, $contract);
    }

    /**
     * stdClass của contract → mảng PHP, giữ đúng giá trị JSON.
     *
     * @return array<string, mixed>
     */
    protected static function toArray(stdClass $value): array
    {
        return json_decode((string) json_encode($value, JSON_THROW_ON_ERROR), true, 64, JSON_THROW_ON_ERROR);
    }

    protected function recordChange(Request $request, string $action, string $subjectType, string $subjectId): void
    {
        $user = $request->attributes->get(AuthenticateBearer::USER);
        $this->audit->record($action, TokenSubject::User, $user instanceof User ? $user->id : null, $subjectType, $subjectId, RequestId::of($request));
    }

    protected static function category(string $id): Category
    {
        return Category::query()->find($id) ?? throw new CloudApiException(CloudErrorCode::CatalogItemNotFound);
    }

    protected static function gamePack(string $id): GamePack
    {
        return GamePack::query()->find($id) ?? throw new CloudApiException(CloudErrorCode::CatalogItemNotFound);
    }

    protected static function question(string $id): Question
    {
        return Question::query()->find($id) ?? throw new CloudApiException(CloudErrorCode::CatalogItemNotFound);
    }
}
