# Build installer Windows từ đúng commit đang checkout và ghi thông tin phát hành cạnh nó.
# Cần $env:LIVE_QUIZ_PACKAGE_TRUSTED_KEYS (khóa công khai của Cloud, dạng key-id=public_key).
#   -LocalCloud  bản dùng với Cloud trong Docker trên chính máy này: đóng sẵn địa chỉ, chứng chỉ và
#                khóa của infrastructure/local. Không gửi bản này cho người khác.
#   -AllowDirty  chỉ để thử script; bản build không dùng để phát hành.
param([switch]$LocalCloud, [switch]$AllowDirty)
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
# Biến còn sót trong cửa sổ lệnh không được lọt vào bản phát hành.
$env:LIVE_QUIZ_BUILT_IN_LOCAL_CA = $null
if ($LocalCloud) {
    $local = Join-Path $repoRoot 'infrastructure/local'
    $envFile = Join-Path $local '.env'
    $caFile = Join-Path $local 'caddy-root.crt'
    if (-not ((Test-Path $envFile) -and (Test-Path $caFile))) {
        throw 'Chưa có Cloud local. Chạy infrastructure\local\init.ps1 trước.'
    }
    $settings = Get-Content $envFile
    $portLine = $settings | Select-String '^CORE_HTTPS_PORT=(\d+)$'
    $port = $portLine ? $portLine.Matches[0].Groups[1].Value : '8443'
    $env:LIVE_QUIZ_BUILT_IN_CLOUD_ORIGIN = "https://localhost:$port"
    $env:LIVE_QUIZ_BUILT_IN_LOCAL_CA = [Convert]::ToBase64String([Security.Cryptography.X509Certificates.X509Certificate2]::new($caFile).RawData)
    $env:LIVE_QUIZ_PACKAGE_TRUSTED_KEYS = ($settings | Select-String '^LIVE_QUIZ_PACKAGE_TRUSTED_KEYS=(.+)$').Matches[0].Groups[1].Value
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
# Không gọi qua npx: npx.ps1 do npm tự sinh làm mất dấu "--", nên --locked không tới được Cargo.
try { node node_modules/@tauri-apps/cli/tauri.js build -- --locked } finally { Pop-Location }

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
    cloud_origin = $env:LIVE_QUIZ_BUILT_IN_CLOUD_ORIGIN
    is_local_cloud = [bool]$LocalCloud
    package_key_ids = @($env:LIVE_QUIZ_PACKAGE_TRUSTED_KEYS -split ',' | ForEach-Object { ($_ -split '=')[0].Trim() })
}
$release | ConvertTo-Json | Set-Content (Join-Path $bundle 'release.json')
$release | Format-List
Write-Output "Installer: $($installer.FullName)"
if (-not $release.is_signed) {
    Write-Warning 'Installer chưa ký số: Windows SmartScreen sẽ cảnh báo người dùng. Chỉ dùng để thử nội bộ.'
}
