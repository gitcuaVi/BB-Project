<?php

declare(strict_types=1);

namespace App\Catalog\Import;

use App\Catalog\CatalogAuthoring;
use App\Catalog\GamePackStatus;
use App\Entitlements\AccessTier;
use App\Identity\AuditLogger;
use App\Models\Category;
use App\Models\GamePack;
use App\Publishing\Publisher;
use App\Publishing\PublishOutcome;
use Illuminate\Support\Facades\DB;

/**
 * Đưa bản nháp của một bộ về đúng nội dung file rồi publish, tất cả trong một transaction: publish
 * không được thì bản nháp giữ nguyên. Chạy lại cùng nội dung không đổi gì (idempotent).
 */
final class QuestionImporter
{
    private const DEFAULT_CATEGORY = 'Câu hỏi của tôi';

    public function __construct(
        private readonly CatalogAuthoring $authoring,
        private readonly Publisher $publisher,
        private readonly AuditLogger $audit,
    ) {}

    /** @param  non-empty-list<array<string, mixed>>  $contents */
    public function plan(string $title, array $contents): ImportPlan
    {
        $packs = GamePack::query()->where('title', $title)->where('status', GamePackStatus::Draft)->limit(2)->lockForUpdate()->get();
        if ($packs->count() > 1) {
            throw new QuestionImportException(["Có nhiều bộ cùng tên \"{$title}\" nên không biết sửa bộ nào. Hãy dùng tên khác hoặc lưu trữ bộ thừa."]);
        }

        return ImportPlan::between($packs->first(), $contents);
    }

    /**
     * @param  non-empty-list<array<string, mixed>>  $contents
     * @param  string|null  $category  null giữ category hiện tại, hoặc dùng category mặc định cho bộ mới
     * @return array{ImportPlan, PublishOutcome}
     */
    public function import(string $title, ?string $category, array $contents, bool $deleteMissing): array
    {
        return DB::transaction(function () use ($title, $category, $contents, $deleteMissing): array {
            $plan = $this->plan($title, $contents);
            if ($plan->missing !== [] && ! $deleteMissing) {
                throw self::missingQuestions($plan);
            }
            $pack = $this->preparePack($plan->pack, $title, $category);
            if ($plan->hasChanges()) {
                $this->apply($plan, $pack);
                $this->record('catalog_questions_imported', 'game_pack', $pack->id, ['added' => $plan->added, 'changed' => $plan->changed, 'deleted' => count($plan->missing)]);
            }
            $outcome = $this->publisher->publish($pack, null, null);
            if ($outcome->isNewVersion) {
                $this->record('catalog_version_published', 'published_version', $outcome->version->id);
            }

            return [$plan, $outcome];
        });
    }

    private function preparePack(?GamePack $pack, string $title, ?string $categoryTitle): GamePack
    {
        if ($pack !== null && $categoryTitle === null) {
            return $pack;
        }
        $category = $this->category($categoryTitle ?? self::DEFAULT_CATEGORY);
        if ($pack === null) {
            $pack = GamePack::create(['category_id' => $category->id, 'title' => $title, 'access_tier' => AccessTier::Free, 'status' => GamePackStatus::Draft]);
            $this->record('catalog_game_pack_created', 'game_pack', $pack->id);
        } elseif ($pack->category_id !== $category->id) {
            $pack->fill(['category_id' => $category->id])->save();
            $this->record('catalog_game_pack_updated', 'game_pack', $pack->id);
        }

        return $pack;
    }

    private function category(string $title): Category
    {
        $category = Category::query()->where('title', $title)->oldest()->orderBy('id')->first();
        if ($category === null) {
            $category = Category::create(['title' => $title]);
            $this->record('catalog_category_created', 'category', $category->id);
        }

        return $category;
    }

    private function apply(ImportPlan $plan, GamePack $pack): void
    {
        foreach ($plan->missing as $question) {
            $this->authoring->deleteQuestion($question, $pack);
        }
        // Đi từ đầu file: sau mỗi bước, các vị trí 1..n đã đúng thứ tự file.
        foreach ($plan->entries as $index => ['content' => $content, 'existing' => $existing]) {
            if ($existing === null) {
                $this->authoring->createQuestion($pack, $content, $index + 1);
            } else {
                $this->authoring->updateQuestion($existing, $pack, $content, $index + 1);
            }
        }
    }

    private static function missingQuestions(ImportPlan $plan): QuestionImportException
    {
        $prompts = array_map(fn ($question): string => '- '.$question->content['prompt'], $plan->missing);

        return new QuestionImportException([
            count($prompts).' câu đang có trong bộ nhưng không có trong file:',
            ...$prompts,
            'Thêm --delete-missing (script local: -DeleteMissing) nếu muốn xóa các câu này, hoặc bổ sung chúng vào file.',
        ]);
    }

    /** @param  array<string, scalar|null>  $metadata */
    private function record(string $action, string $subjectType, string $subjectId, array $metadata = []): void
    {
        $this->audit->record($action, null, null, $subjectType, $subjectId, null, ['source' => 'console', ...$metadata]);
    }
}
