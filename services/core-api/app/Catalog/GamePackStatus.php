<?php

declare(strict_types=1);

namespace App\Catalog;

enum GamePackStatus: string
{
    /** Đang soạn: sửa được câu hỏi và asset. */
    case Draft = 'draft';
    /** Ngừng soạn: chỉ đọc. Version đã publish vẫn chạy được (12.03). */
    case Archived = 'archived';
}
