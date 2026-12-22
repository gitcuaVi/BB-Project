<?php

declare(strict_types=1);

namespace Tests\Feature\Catalog;

use App\Models\AuditLog;
use App\Models\Category;
use App\Models\GamePack;
use App\Models\PublishedVersion;
use App\Models\Question;
use Illuminate\Database\Eloquent\Collection;
use Illuminate\Support\Facades\Artisan;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\Feature\Publishing\PublishingTestCase;

final class ImportQuestionsCommandTest extends PublishingTestCase
{
    private const TITLE = 'Bộ của tôi';

    private const TWO_QUESTIONS = "Câu hỏi,Đáp án,Gợi ý\nCái ghế tiếng Anh là gì?,CHAIR,C___R\nCái cửa tiếng Anh là gì?,DOOR,D__R\n";

    /** @var list<string> */
    private array $temporaryFiles = [];

    protected function tearDown(): void
    {
        array_map(unlink(...), $this->temporaryFiles);
        parent::tearDown();
    }

    public function test_template_imports_every_question_type_and_studio_accepts_the_package(): void
    {
        [$exitCode, $output] = $this->importFile(base_path('resources/question-import-template.csv'));

        $this->assertSame(0, $exitCode, $output);
        $this->assertStringContainsString('1.0.0', $output);
        $this->assertSame(['exact_word', 'multiple_choice', 'exact_number'], $this->questions()->pluck('question_type')->unique()->values()->all());
        $version = PublishedVersion::query()->sole();
        $this->assertNull($version->published_by);
        $download = $this->download($version->id);
        $this->assertSame('activate', $this->studio()->verify($download['change'], $download['manifest'], $download['files']));
    }

    public function test_blank_optional_cells_use_defaults_and_choices_imply_multiple_choice(): void
    {
        $this->assertImported("Câu hỏi,Đáp án,A,B,C,D,Giây,Bật\n  Cái   ghế? ,b,TABLE,CHAIR,,,15,\nCái cửa?,DOOR,,,,,,không\n");

        [$choice, $word] = $this->questions()->pluck('content')->all();
        $this->assertEquals([
            'question_type' => 'multiple_choice', 'prompt' => 'Cái ghế?', 'answer' => 'B',
            'choices' => [['choice_key' => 'A', 'label' => 'TABLE'], ['choice_key' => 'B', 'label' => 'CHAIR']],
            'duration_ms' => 15000, 'base_score' => 100, 'difficulty' => 'normal', 'is_enabled' => true,
        ], $choice);
        $this->assertEquals([
            'question_type' => 'exact_word', 'prompt' => 'Cái cửa?', 'answer' => 'DOOR',
            'duration_ms' => 10000, 'base_score' => 100, 'difficulty' => 'normal', 'is_enabled' => false,
        ], $word);
    }

    /** @return array<string, array{string}> */
    public static function excelVariants(): array
    {
        return [
            'BOM và CRLF' => ["\u{FEFF}Câu hỏi,Đáp án\r\n\"Ghế, bàn?\",CHAIR\r\n"],
            'dấu chấm phẩy' => ["Câu hỏi;Đáp án\r\nGhế, bàn?;CHAIR\r\n"],
            'tab' => ["CÂU HỎI\tĐÁP ÁN\nGhế, bàn?\tCHAIR"],
            'tiếng Việt tổ hợp, cột và dòng trống' => ["Ca\u{0302}u ho\u{0309}i,\u{0110}a\u{0301}p a\u{0301}n,,\n,,,\n\"Ghế, bàn?\",CHAIR,,\n\n"],
        ];
    }

    #[DataProvider('excelVariants')]
    public function test_reads_what_excel_writes(string $csv): void
    {
        $this->assertImported($csv);
        $this->assertSame('Ghế, bàn?', $this->questions()->sole()->content['prompt']);
    }

    public function test_reimporting_the_same_file_changes_nothing(): void
    {
        $this->assertImported(self::TWO_QUESTIONS);
        $before = $this->questions()->toArray();
        $audits = AuditLog::query()->count();

        $output = $this->assertImported(self::TWO_QUESTIONS);

        $this->assertStringContainsString('không đổi', $output);
        $this->assertSame($before, $this->questions()->toArray());
        $this->assertSame(1, PublishedVersion::query()->count());
        $this->assertSame($audits, AuditLog::query()->count());
    }

    public function test_edited_file_keeps_question_ids_and_follows_the_file_order(): void
    {
        $this->assertImported(self::TWO_QUESTIONS);
        [$chair, $door] = $this->questions()->pluck('id')->all();

        $output = $this->assertImported("Câu hỏi,Đáp án,Điểm\nCái cửa tiếng Anh là gì?,DOOR,200\nCái bàn?,TABLE,\ncái ghế tiếng Anh là gì?,CHAIR,\n");

        $this->assertStringContainsString('thêm 1, sửa 2, giữ nguyên 0', $output);
        $after = $this->questions();
        $this->assertSame([1, 2, 3], $after->pluck('position')->all());
        [$first, , $third] = $after->pluck('id')->all();
        $this->assertSame([$door, $chair], [$first, $third]);
        [$doorContent] = $after->pluck('content')->all();
        $this->assertSame(200, $doorContent['base_score']);
        $this->assertArrayNotHasKey('display_pattern', $doorContent);
        $this->assertSame('1.1.0', GamePack::query()->sole()->latest_published_version);
    }

    public function test_questions_missing_from_the_file_are_deleted_only_when_asked(): void
    {
        $this->assertImported(self::TWO_QUESTIONS);
        $onlyDoor = "Câu hỏi,Đáp án\nCái cửa tiếng Anh là gì?,DOOR\n";

        $output = $this->assertRefused($onlyDoor);
        $this->assertStringContainsString('Cái ghế tiếng Anh là gì?', $output);
        $this->assertStringContainsString('--delete-missing', $output);
        $this->assertSame(2, Question::query()->count());

        $this->assertImported($onlyDoor, ['--delete-missing' => true]);
        $this->assertSame([1], $this->questions()->pluck('position')->all());
        $this->assertSame('2.0.0', GamePack::query()->sole()->latest_published_version);
    }

    /** @return array<string, array{string, string}> */
    public static function invalidFiles(): array
    {
        $row = fn (string $cells): string => "Câu hỏi,Đáp án,Gợi ý,Loại,A,B,Giây,Điểm,Độ khó,Bật\nTốt?,OK,,,,,,,,\n{$cells}\n";

        return [
            'thiếu cột' => ["Câu hỏi\nGhế?\n", 'Thiếu cột "đáp án"'],
            'cột lạ' => ["Câu hỏi,Đáp án,Diem\nGhế?,CHAIR,1\n", 'Không biết cột "Diem"'],
            'cột lặp' => ["Câu hỏi,Đáp án,đáp án\nGhế?,CHAIR,1\n", 'lặp lại'],
            'thừa ô vì dấu phẩy không có nháy' => ["Câu hỏi,Đáp án\nGhế, bàn?,CHAIR\n", 'Dòng 2'],
            'không có câu nào' => ["Câu hỏi,Đáp án\n\n", 'không có câu hỏi nào'],
            'file rỗng' => ['', 'Thiếu cột'],
            'không phải UTF-8' => ["C\xE2u h\xF2i,x\n", 'CSV UTF-8'],
            'trống câu hỏi' => [$row(',CHAIR,,,,,,,,'), 'Dòng 3: thiếu câu hỏi'],
            'trống đáp án' => [$row('Ghế?,,,,,,,,,'), 'Dòng 3: thiếu đáp án'],
            'câu hỏi quá dài' => [$row(str_repeat('a', 301).',CHAIR,,,,,,,,'), '300 ký tự'],
            'đáp án có ký tự ẩn' => [$row("Ghế?,CH\u{200B}AIR,,,,,,,,"), 'ký tự ẩn'],
            'gợi ý lệch' => [$row('Ghế?,CHAIR,C__R,,,,,,,'), 'gợi ý "C__R" không khớp'],
            'gợi ý cho câu số' => [$row('2+3?,5,_,số,,,,,,'), 'gợi ý chỉ dùng'],
            'loại lạ' => [$row('Ghế?,CHAIR,,ảnh,,,,,,'), 'loại "ảnh"'],
            'số dùng dấu phẩy' => [$row('Nửa của 3?,"1,5",,số,,,,,,'), 'dấu chấm'],
            'lựa chọn cho câu chữ' => [$row('Ghế?,CHAIR,,chữ,X,Y,,,,'), 'lựa chọn'],
            'một lựa chọn' => [$row('Ghế?,A,,,X,,,,,'), 'ít nhất hai'],
            'đáp án ngoài lựa chọn' => [$row('Ghế?,C,,,X,Y,,,,'), 'đáp án phải là'],
            'thời gian' => [$row('Ghế?,CHAIR,,,,,2,,,'), 'từ 3 đến 120'],
            'điểm' => [$row('Ghế?,CHAIR,,,,,,1.5,,'), 'từ 1 đến 10000'],
            'độ khó' => [$row('Ghế?,CHAIR,,,,,,,siêu khó,'), 'độ khó'],
            'bật' => [$row('Ghế?,CHAIR,,,,,,,,x'), 'có hoặc không'],
            'câu hỏi trùng' => [$row('  tốt? ,CHAIR,,,,,,,,'), 'trùng câu hỏi với dòng 2'],
            'tắt hết' => ["Câu hỏi,Đáp án,Bật\nGhế?,CHAIR,không\n", 'đang bật'],
        ];
    }

    #[DataProvider('invalidFiles')]
    public function test_invalid_file_is_explained_and_changes_nothing(string $csv, string $reason): void
    {
        $this->assertStringContainsString($reason, $this->assertRefused($csv));
        $this->assertSame(0, GamePack::query()->count() + Category::query()->count() + AuditLog::query()->where('action', 'like', 'catalog_%')->count());
    }

    public function test_reports_every_bad_row_at_once(): void
    {
        $output = $this->assertRefused("Câu hỏi,Đáp án,Giây\n,CHAIR,1\nCửa?,,\n");
        foreach (['Dòng 2: thiếu câu hỏi', 'Dòng 2: giây', 'Dòng 3: thiếu đáp án'] as $problem) {
            $this->assertStringContainsString($problem, $output);
        }
    }

    public function test_more_than_500_questions_is_refused(): void
    {
        $rows = implode("\n", array_map(fn (int $number): string => "Câu {$number}?,A{$number}", range(1, 501)));
        $this->assertStringContainsString('500', $this->assertRefused("Câu hỏi,Đáp án\n{$rows}"));
        $this->assertSame(0, Question::query()->count());
    }

    public function test_dry_run_reports_without_writing(): void
    {
        $output = $this->assertImported(self::TWO_QUESTIONS, ['--dry-run' => true]);
        $this->assertStringContainsString('thêm 2', $output);
        $this->assertSame(0, GamePack::query()->count());
    }

    public function test_nothing_is_kept_when_publishing_fails(): void
    {
        config(['core.packages.signing_seed' => null]);
        $this->assertStringContainsString('signing', $this->assertRefused(self::TWO_QUESTIONS));
        $this->assertSame(0, GamePack::query()->count() + Category::query()->count() + Question::query()->count());
    }

    public function test_pack_with_images_is_left_alone(): void
    {
        $packId = $this->createGamePack();
        $this->postQuestion($packId, self::exactWord(['question_type' => 'image_word', 'image_asset_id' => $this->uploadPng($packId)]))->assertCreated();

        $output = $this->assertRefused(self::TWO_QUESTIONS, ['title' => 'Đồ vật trong nhà', '--delete-missing' => true]);

        $this->assertStringContainsString('ảnh', $output);
        $this->assertSame(1, Question::query()->count());
    }

    public function test_ambiguous_title_is_refused_and_archived_pack_is_not_reused(): void
    {
        $first = $this->createGamePack();
        $second = $this->createGamePack();
        $this->assertStringContainsString('nhiều bộ', $this->assertRefused(self::TWO_QUESTIONS, ['title' => 'Đồ vật trong nhà']));

        foreach ([$first, $second] as $packId) {
            $this->withToken($this->editorToken)->postJson("/v1/catalog/game-packs/{$packId}/archive")->assertOk();
        }
        $this->assertImported(self::TWO_QUESTIONS, ['title' => 'Đồ vật trong nhà']);
        $this->assertSame(3, GamePack::query()->count());
    }

    public function test_category_is_reused_and_can_be_changed_later(): void
    {
        $english = $this->createCategory('Học tiếng Anh');
        foreach ([['--category' => 'Học tiếng Anh'], []] as $arguments) {
            $this->assertImported(self::TWO_QUESTIONS, $arguments);
            $this->assertSame([$english, '1.0.0'], $this->categoryAndVersion());
        }

        $this->assertImported(self::TWO_QUESTIONS, ['--category' => 'Đố vui']);
        $quiz = Category::query()->where('title', 'Đố vui')->sole();
        $this->assertSame([$quiz->id, '1.0.1'], $this->categoryAndVersion());
    }

    public function test_audit_records_counts_without_question_text(): void
    {
        $this->assertImported(self::TWO_QUESTIONS);
        $audit = AuditLog::query()->where('action', 'catalog_questions_imported')->sole();
        $this->assertSame(GamePack::query()->sole()->id, $audit->subject_id);
        $this->assertEquals(['source' => 'console', 'added' => 2, 'changed' => 0, 'deleted' => 0], $audit->metadata);
        $this->assertSame(1, AuditLog::query()->where('action', 'catalog_version_published')->count());
    }

    /** @return array{string, string|null} */
    private function categoryAndVersion(): array
    {
        $pack = GamePack::query()->sole();

        return [$pack->category_id, $pack->latest_published_version];
    }

    /** @return Collection<int, Question> */
    private function questions(): Collection
    {
        return Question::query()->orderBy('position')->get();
    }

    /** @param  array<string, string|bool>  $arguments */
    private function assertImported(string $csv, array $arguments = []): string
    {
        [$exitCode, $output] = $this->importCsv($csv, $arguments);
        $this->assertSame(0, $exitCode, $output);

        return $output;
    }

    /** @param  array<string, string|bool>  $arguments */
    private function assertRefused(string $csv, array $arguments = []): string
    {
        [$exitCode, $output] = $this->importCsv($csv, $arguments);
        $this->assertSame(1, $exitCode, $output);

        return $output;
    }

    /**
     * @param  array<string, string|bool>  $arguments
     * @return array{int, string}
     */
    private function importCsv(string $csv, array $arguments): array
    {
        $path = (string) tempnam(sys_get_temp_dir(), 'lqs');
        $this->temporaryFiles[] = $path;
        file_put_contents($path, $csv);

        return $this->importFile($path, $arguments);
    }

    /**
     * @param  array<string, string|bool>  $arguments
     * @return array{int, string}
     */
    private function importFile(string $path, array $arguments = []): array
    {
        $exitCode = Artisan::call('core:import-questions', ['file' => $path, 'title' => self::TITLE, ...$arguments]);

        return [$exitCode, Artisan::output()];
    }
}
