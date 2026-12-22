# In mã kích hoạt mới (dùng một lần, hết hạn sau vài phút) cho tài khoản streamer@example.test.
. (Join-Path $PSScriptRoot 'cloud-api.ps1')

$token = Get-LocalCloudToken 'streamer@example.test'
(Invoke-LocalCloud POST '/v1/me/activation-codes' -Token $token).activation_code
