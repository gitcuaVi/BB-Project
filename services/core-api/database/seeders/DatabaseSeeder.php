<?php

declare(strict_types=1);

namespace Database\Seeders;

use App\Identity\Role;
use App\Models\User;
use Illuminate\Database\Seeder;

/** Dữ liệu cho môi trường local; không chạy trên production. */
class DatabaseSeeder extends Seeder
{
    public function run(): void
    {
        User::factory()->role(Role::Admin)->create(['name' => 'Local Admin', 'email' => 'admin@example.test']);
        User::factory()->role(Role::Streamer)->create(['name' => 'Local Streamer', 'email' => 'streamer@example.test']);
    }
}
