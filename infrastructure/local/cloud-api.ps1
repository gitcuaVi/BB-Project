# Gọi Cloud local bằng tài khoản seed. Dot-source từ các script cùng thư mục.
$ErrorActionPreference = 'Stop'

$portLine = Get-Content (Join-Path $PSScriptRoot '.env') | Select-String '^CORE_HTTPS_PORT=(\d+)$'
$CloudOrigin = "https://localhost:$($portLine ? $portLine.Matches[0].Groups[1].Value : '8443')"

# Mật khẩu dev công khai của UserFactory::PASSWORD; chỉ có trong image local, cổng chỉ mở ở 127.0.0.1.
$SeedPassword = 'correct-horse-battery'

function Invoke-LocalCloud([string]$Method, [string]$Path, [string]$Token, [hashtable]$Body) {
    $request = @{
        Method = $Method
        Uri = "$CloudOrigin$Path"
        ContentType = 'application/json'
        # Chỉ gọi localhost; client Studio vẫn kiểm chứng chỉ thật qua LIVE_QUIZ_CLOUD_DEV_CA.
        SkipCertificateCheck = $true
    }
    if ($Token) { $request.Headers = @{ Authorization = "Bearer $Token" } }
    if ($null -ne $Body) { $request.Body = ConvertTo-Json (@{ schema_version = 1 } + $Body) -Depth 8 }
    Invoke-RestMethod @request
}

function Get-LocalCloudToken([string]$Email) {
    (Invoke-LocalCloud POST '/v1/auth/login' -Body @{ email = $Email; password = $SeedPassword }).access_token
}
