# Nhập bộ câu hỏi của bạn từ file CSV vào Cloud local rồi phát hành cho Studio.
#   pwsh infrastructure\local\import-questions.ps1 D:\cau-hoi.csv 'Tên bộ câu hỏi'
# Cách soạn file: docs/operations/LOCAL_CLOUD.md
param(
    [Parameter(Mandatory)][string]$CsvPath,
    [Parameter(Mandatory)][string]$Title,
    [string]$Category,
    # Xóa các câu đang có trong bộ nhưng không có trong file.
    [switch]$DeleteMissing,
    # Chỉ kiểm file và báo thay đổi, không ghi gì.
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$composeFile = Join-Path $PSScriptRoot 'compose.yaml'
$csvFile = Get-Item -LiteralPath $CsvPath
if (-not (docker compose -f $composeFile ps -q --status running core-api)) {
    throw 'Cloud local chưa chạy. Chạy infrastructure\local\init.ps1 trước.'
}

$options = @(
    if ($Category) { "--category=$Category" }
    if ($DeleteMissing) { '--delete-missing' }
    if ($DryRun) { '--dry-run' }
)
# Chép nguyên byte vào container: đẩy qua pipeline của PowerShell sẽ che mất lỗi sai bảng mã.
$containerFile = "/tmp/import-$([guid]::NewGuid()).csv"
docker compose -f $composeFile cp $csvFile.FullName "core-api:$containerFile" 2>$null
if ($LASTEXITCODE -ne 0) { throw "Không chép được $($csvFile.FullName) vào container core-api." }
try {
    docker compose -f $composeFile exec -T core-api php artisan core:import-questions @options -- $containerFile $Title
    $importExitCode = $LASTEXITCODE
} finally {
    docker compose -f $composeFile exec -T -u root core-api rm -f $containerFile
}
exit $importExitCode
