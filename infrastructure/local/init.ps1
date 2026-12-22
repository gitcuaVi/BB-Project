# Dựng Cloud local: tạo secret ngẫu nhiên (một lần), chạy compose, nạp tài khoản mẫu, xuất CA cho Studio.
# Chạy lại an toàn: secret và dữ liệu đã có được giữ nguyên.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$envFile = Join-Path $PSScriptRoot '.env'
$composeFile = Join-Path $PSScriptRoot 'compose.yaml'
$caFile = Join-Path $PSScriptRoot 'caddy-root.crt'
$image = 'live-quiz-core-api:local'
$repoRoot = Resolve-Path (Join-Path $PSScriptRoot '../..')

function New-RandomBase64([int]$ByteCount) {
    [Convert]::ToBase64String([Security.Cryptography.RandomNumberGenerator]::GetBytes($ByteCount))
}

docker build -f (Join-Path $repoRoot 'services/core-api/Dockerfile') --target local -t $image $repoRoot

if (-not (Test-Path $envFile)) {
    # Volume cũ giữ mật khẩu cũ; tạo secret mới lúc này chỉ dẫn tới lỗi đăng nhập khó hiểu.
    if (docker volume ls -q --filter 'name=^live-quiz-cloud_postgres-data$') {
        throw 'Còn volume live-quiz-cloud_postgres-data nhưng thiếu infrastructure/local/.env. Khôi phục .env cũ, hoặc tự xóa volume nếu không cần dữ liệu.'
    }
    $keyOutput = docker run --rm $image php artisan core:package-signing-key local-dev --no-ansi
    $seed = ($keyOutput | Select-String '^CORE_PACKAGE_SIGNING_SEED=(.+)$').Matches[0].Groups[1].Value.Trim()
    $publicKey = ($keyOutput | Select-String '^public key .*: (\S+)$').Matches[0].Groups[1].Value.Trim()
    @(
        "APP_KEY=base64:$(New-RandomBase64 32)"
        "POSTGRES_PASSWORD=$((New-RandomBase64 24) -replace '[^A-Za-z0-9]', '')"
        'CORE_PACKAGE_SIGNING_KEY_ID=local-dev'
        "CORE_PACKAGE_SIGNING_SEED=$seed"
        '# Khóa công khai, dùng khi build Studio.'
        "LIVE_QUIZ_PACKAGE_TRUSTED_KEYS=local-dev=$publicKey"
    ) | Set-Content -Path $envFile
}

docker compose -f $composeFile up -d --no-build --wait caddy scheduler

# Không chờ: sao lưu lỗi không được cản Cloud chạy; tình trạng in ở cuối.
docker compose -f $composeFile up -d --no-build backup-daily

$userCount = docker compose -f $composeFile exec -T postgres psql -U live_quiz -d live_quiz -tAc 'select count(*) from users'
if ([int]$userCount -eq 0) {
    docker compose -f $composeFile exec -T core-api php artisan db:seed --force
}

docker compose -f $composeFile cp caddy:/data/caddy/pki/authorities/local/root.crt $caFile

$settings = Get-Content $envFile
$portLine = $settings | Select-String '^CORE_HTTPS_PORT=(\d+)$'
$port = $portLine ? $portLine.Matches[0].Groups[1].Value : '8443'
$trustedKeys = ($settings | Select-String '^LIVE_QUIZ_PACKAGE_TRUSTED_KEYS=(.+)$').Matches[0].Groups[1].Value

Write-Output ''
Write-Output "Cloud local: https://localhost:$port"
$backupLine = $settings | Select-String '^BACKUP_PATH=(.+)$'
$backupRoot = $backupLine ? $backupLine.Matches[0].Groups[1].Value : (Join-Path $PSScriptRoot 'backups')
$dailyBackups = [IO.Path]::GetFullPath((Join-Path $backupRoot 'daily'), $PSScriptRoot)
$newestVerified = Get-ChildItem $dailyBackups -Filter 'VERIFIED' -Recurse -Depth 1 -ErrorAction Ignore |
    Sort-Object LastWriteTime | Select-Object -Last 1
Write-Output "Sao lưu tự động mỗi ngày vào: $dailyBackups"
if ($newestVerified) {
    Write-Output "  Bản đã khôi phục thử gần nhất: $($newestVerified.Directory.Name)"
    if ($newestVerified.LastWriteTime -lt (Get-Date).AddDays(-2)) {
        Write-Warning "Hơn hai ngày chưa có bản sao lưu mới. Nếu Cloud vẫn chạy trong thời gian đó, xem: docker compose -f infrastructure\local\compose.yaml logs backup-daily"
    }
} else {
    Write-Output '  Bản đầu tiên đang được tạo.'
}
Write-Output 'Đặt trước khi build và mở Studio (debug):'
Write-Output "  `$env:LIVE_QUIZ_PACKAGE_TRUSTED_KEYS = '$trustedKeys'"
Write-Output "  `$env:LIVE_QUIZ_CLOUD_ORIGIN = 'https://localhost:$port'"
Write-Output "  `$env:LIVE_QUIZ_CLOUD_DEV_CA = '$caFile'"
