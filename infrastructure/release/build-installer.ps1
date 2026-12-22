# Build installer Windows từ đúng commit đang checkout và ghi thông tin phát hành cạnh nó.
# Cần $env:LIVE_QUIZ_PACKAGE_TRUSTED_KEYS (khóa công khai của Cloud, dạng key-id=public_key).
#   -AllowDirty  chỉ để thử script; bản build không dùng để phát hành.
param([switch]$AllowDirty)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot '../..')
$studio = Join-Path $repoRoot 'apps/studio'
$overlay = Join-Path $repoRoot 'apps/overlay'
$bundle = Join-Path $studio 'src-tauri/target/release/bundle/nsis'

$commit = git -C $repoRoot rev-parse HEAD
$isDirty = [bool](git -C $repoRoot status --porcelain)
if ($isDirty -and -not $AllowDirty) {
    throw 'Working tree có thay đổi chưa commit. Bản phát hành phải build từ một tag sạch.'
}
if (-not $env:LIVE_QUIZ_PACKAGE_TRUSTED_KEYS) {
    throw 'Chưa đặt LIVE_QUIZ_PACKAGE_TRUSTED_KEYS. Studio build thiếu khóa sẽ không tải được bộ câu hỏi nào.'
}

# Installer phiên bản cũ còn sót lại sẽ bị nhầm với kết quả lần này.
if (Test-Path $bundle) { Remove-Item -Recurse -Force $bundle }

npm --prefix $overlay ci
npm --prefix $overlay run build
npm --prefix $studio ci
Push-Location $studio
try { npx tauri build -- --locked } finally { Pop-Location }

if ((git -C $repoRoot rev-parse HEAD) -ne $commit) { throw 'HEAD đã đổi trong lúc build; build lại từ một commit cố định.' }
$installer = Get-ChildItem $bundle -Filter '*-setup.exe' | Select-Object -First 1
if (-not $installer) { throw "Không thấy installer trong $bundle" }
$signature = Get-AuthenticodeSignature $installer.FullName
$release = [ordered]@{
    file = $installer.Name
    sha256 = (Get-FileHash $installer.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    size_bytes = $installer.Length
    commit = $commit
    is_dirty = $isDirty
    tag = (git -C $repoRoot tag --points-at HEAD | Select-Object -First 1)
    is_signed = $signature.Status -eq 'Valid'
    package_key_ids = @($env:LIVE_QUIZ_PACKAGE_TRUSTED_KEYS -split ',' | ForEach-Object { ($_ -split '=')[0].Trim() })
}
$release | ConvertTo-Json | Set-Content (Join-Path $bundle 'release.json')
$release | Format-List
if (-not $release.is_signed) {
    Write-Warning 'Installer chưa ký số: Windows SmartScreen sẽ cảnh báo người dùng. Chỉ dùng để thử nội bộ.'
}
