<?php

declare(strict_types=1);

namespace App\Console\Commands;

use App\Catalog\Import\CellText;
use App\Catalog\Import\ImportPlan;
use App\Catalog\Import\QuestionCsv;
use App\Catalog\Import\QuestionImporter;
use App\Catalog\Import\QuestionImportException;
use App\Http\Errors\CloudApiException;
use Illuminate\Console\Command;
use Symfony\Component\Console\Formatter\OutputFormatter;

/** Nhập bộ câu hỏi từ CSV và publish để Studio tải về. Cloud chưa có trang web soạn câu hỏi. */
final class ImportQuestions extends Command
{
    private const MAX_FILE_BYTES = 5 * 1024 * 1024;

    private const MAX_TITLE_CHARACTERS = 200;

    private const MAX_CATEGORY_CHARACTERS = 120;

    protected $signature = 'core:import-questions
        {file : Đường dẫn file CSV UTF-8}
        {title : Tên bộ câu hỏi; bộ đã có thì được cập nhật theo file}
        {--category= : Tên nhóm; bỏ trống thì giữ nhóm hiện tại}
        {--delete-missing : Xóa các câu đang có trong bộ nhưng không có trong file}
        {--dry-run : Chỉ kiểm file và báo thay đổi, không ghi gì}';

    protected $description = 'Nhập bộ câu hỏi từ file CSV rồi phát hành cho Studio';

    public function handle(QuestionCsv $csv, QuestionImporter $importer): int
    {
        try {
            $title = self::name((string) $this->argument('title'), 'Tên bộ', self::MAX_TITLE_CHARACTERS);
            $category = $this->option('category');
            $category = is_string($category) ? self::name($category, 'Tên nhóm', self::MAX_CATEGORY_CHARACTERS) : null;
            $contents = $csv->parse(self::contentsOf((string) $this->argument('file')));

            if ($this->option('dry-run')) {
                $this->report($title, $importer->plan($title, $contents));
                $this->line('Chỉ kiểm thử, chưa ghi gì.');

                return self::SUCCESS;
            }
            [$plan, $outcome] = $importer->import($title, $category, $contents, (bool) $this->option('delete-missing'));
        } catch (QuestionImportException $exception) {
            foreach ($exception->problems as $problem) {
                $this->error(OutputFormatter::escape($problem));
            }
            $this->line('Chưa có gì thay đổi.');

            return self::FAILURE;
        } catch (CloudApiException $exception) {
            $this->error(OutputFormatter::escape("Không phát hành được: {$exception->getMessage()}"));
            $this->line('Chưa có gì thay đổi.');

            return self::FAILURE;
        }

        $this->report($title, $plan);
        $version = $outcome->version->game_pack_version;
        $this->info($outcome->isNewVersion
            ? "Đã phát hành version {$version}. Trong Studio bấm \"Đồng bộ catalog\" để tải."
            : "Nội dung không đổi, vẫn là version {$version}.");

        return self::SUCCESS;
    }

    private function report(string $title, ImportPlan $plan): void
    {
        $missing = count($plan->missing);
        $this->line(OutputFormatter::escape("\"{$title}\": thêm {$plan->added}, sửa {$plan->changed}, giữ nguyên {$plan->unchanged()}, không có trong file {$missing}."));
    }

    private static function name(string $text, string $label, int $maximum): string
    {
        $name = CellText::clean($text);
        if ($name === '' || mb_strlen($name) > $maximum) {
            throw new QuestionImportException(["{$label} phải có từ 1 đến {$maximum} ký tự."]);
        }

        return $name;
    }

    private static function contentsOf(string $path): string
    {
        $size = is_file($path) && is_readable($path) ? filesize($path) : false;
        if ($size === false) {
            throw new QuestionImportException(["Không đọc được file {$path}."]);
        }
        $contents = $size > self::MAX_FILE_BYTES ? false : file_get_contents($path);
        if ($contents === false) {
            throw new QuestionImportException(['File lớn quá 5 MiB hoặc không đọc được.']);
        }

        return $contents;
    }
}
