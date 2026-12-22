<?php

declare(strict_types=1);

namespace App\Catalog\Import;

use RuntimeException;

/** File hoặc bộ câu hỏi không nhập được; `problems` là các câu giải thích cho người soạn. */
final class QuestionImportException extends RuntimeException
{
    /** @param  non-empty-list<string>  $problems */
    public function __construct(public readonly array $problems)
    {
        parent::__construct(implode("\n", $problems));
    }
}
