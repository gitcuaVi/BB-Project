<?php

declare(strict_types=1);

namespace App\Catalog\Import;

use App\Catalog\CatalogAuthoring;
use RuntimeException;

/**
 * Đọc CSV do Excel/Google Sheets lưu: UTF-8 (có hoặc không BOM), ngăn cách bằng phẩy, chấm phẩy
 * hoặc tab. Dòng đầu là tên cột. Trả về nội dung câu hỏi theo thứ tự trong file, hoặc báo mọi lỗi
 * cùng lúc kèm số dòng như Excel hiển thị.
 */
final class QuestionCsv
{
    private const BOM = "\u{FEFF}";

    private const DELIMITERS = [',', ';', "\t"];

    private const REQUIRED_COLUMNS = ['câu hỏi', 'đáp án'];

    public function __construct(private readonly QuestionRowReader $rows) {}

    /** @return non-empty-list<array<string, mixed>> field của câu hỏi (không có question_id) */
    public function parse(string $csv): array
    {
        if (! mb_check_encoding($csv, 'UTF-8')) {
            throw new QuestionImportException(['File không phải UTF-8. Trong Excel, chọn Lưu dưới dạng → "CSV UTF-8 (Comma delimited)".']);
        }
        $records = self::records(str_starts_with($csv, self::BOM) ? substr($csv, strlen(self::BOM)) : $csv);
        $columns = self::columns($records[1] ?? []);
        unset($records[1]);

        $contents = [];
        $problems = [];
        $rowOfPrompt = [];
        foreach ($records as $rowNumber => $cells) {
            if (implode('', $cells) === '') {
                continue;
            }
            try {
                $content = $this->rows->read(self::named($columns, $cells));
                $prompt = CellText::key((string) $content['prompt']);
                if (isset($rowOfPrompt[$prompt])) {
                    throw new QuestionImportException(["trùng câu hỏi với dòng {$rowOfPrompt[$prompt]}"]);
                }
                $rowOfPrompt[$prompt] = $rowNumber;
                $contents[] = $content;
            } catch (QuestionImportException $exception) {
                foreach ($exception->problems as $problem) {
                    $problems[] = "Dòng {$rowNumber}: {$problem}";
                }
            }
        }
        if ($problems !== []) {
            throw new QuestionImportException($problems);
        }

        return self::checkedAsPack($contents);
    }

    /**
     * @param  list<array<string, mixed>>  $contents
     * @return non-empty-list<array<string, mixed>>
     */
    private static function checkedAsPack(array $contents): array
    {
        if ($contents === []) {
            throw new QuestionImportException(['File không có câu hỏi nào.']);
        }
        if (count($contents) > CatalogAuthoring::MAX_QUESTIONS) {
            throw new QuestionImportException(['Mỗi bộ có tối đa '.CatalogAuthoring::MAX_QUESTIONS.' câu hỏi, file có '.count($contents).'.']);
        }
        if (! in_array(true, array_column($contents, 'is_enabled'), true)) {
            throw new QuestionImportException(['Bộ phải có ít nhất một câu hỏi đang bật.']);
        }

        return $contents;
    }

    /** @return array<int, list<string>> số dòng (từ 1) → ô đã làm sạch */
    private static function records(string $csv): array
    {
        $stream = fopen('php://temp', 'r+b');
        if ($stream === false) {
            throw new RuntimeException('Cannot open a temporary stream');
        }
        try {
            fwrite($stream, $csv);
            rewind($stream);
            $delimiter = self::delimiter((string) strtok($csv, "\r\n"));
            $records = [];
            for ($rowNumber = 1; ($cells = fgetcsv($stream, null, $delimiter, '"', '')) !== false; $rowNumber++) {
                $records[$rowNumber] = array_map(fn (?string $cell): string => CellText::clean($cell ?? ''), $cells);
            }

            return $records;
        } finally {
            fclose($stream);
        }
    }

    private static function delimiter(string $header): string
    {
        $counts = array_map(fn (string $delimiter): int => substr_count($header, $delimiter), self::DELIMITERS);

        return self::DELIMITERS[(int) array_search(max($counts), $counts, true)];
    }

    /**
     * @param  list<string>  $header
     * @return array<int, string> vị trí → tên cột; cột không có tên bị bỏ qua
     */
    private static function columns(array $header): array
    {
        $names = array_filter(array_map(CellText::key(...), $header), fn (string $name): bool => $name !== '');
        $problems = [];
        foreach (array_diff(self::REQUIRED_COLUMNS, $names) as $missing) {
            $problems[] = "Thiếu cột \"{$missing}\" ở dòng đầu.";
        }
        foreach (array_diff($names, QuestionRowReader::COLUMNS) as $position => $unknown) {
            $problems[] = "Không biết cột \"{$header[$position]}\". Các cột dùng được: ".implode(', ', QuestionRowReader::COLUMNS).'.';
        }
        foreach (array_keys(array_filter(array_count_values($names), fn (int $count): bool => $count > 1)) as $repeated) {
            $problems[] = "Cột \"{$repeated}\" bị lặp lại.";
        }
        if ($problems !== []) {
            throw new QuestionImportException($problems);
        }

        return $names;
    }

    /**
     * @param  array<int, string>  $columns
     * @param  list<string>  $cells
     * @return array<string, string>
     */
    private static function named(array $columns, array $cells): array
    {
        // Chữ nằm ngoài các cột có tên thường do dấu phẩy trong câu không được bọc nháy.
        if (implode('', array_diff_key($cells, $columns)) !== '') {
            throw new QuestionImportException(['có chữ nằm ngoài các cột có tên. Nếu câu có dấu phẩy, bọc cả ô trong dấu nháy kép.']);
        }

        return array_combine($columns, array_map(fn (int $position): string => $cells[$position] ?? '', array_keys($columns)));
    }
}
