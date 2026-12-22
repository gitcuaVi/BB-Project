# Tạo và phát hành một bộ câu hỏi mẫu trên Cloud local. Bộ đã có thì chỉ phát hành lại bản nháp
# (Cloud trả version cũ nếu nội dung không đổi).
. (Join-Path $PSScriptRoot 'cloud-api.ps1')

$packTitle = 'Đồ vật trong nhà (Cloud local)'
$token = Get-LocalCloudToken 'admin@example.test'

$pack = (Invoke-LocalCloud GET '/v1/catalog/game-packs' -Token $token).game_packs |
    Where-Object title -EQ $packTitle | Select-Object -First 1
if (-not $pack) {
    $category = (Invoke-LocalCloud POST '/v1/catalog/categories' -Token $token -Body @{ title = 'Học tiếng Anh' }).category
    $pack = (Invoke-LocalCloud POST '/v1/catalog/game-packs' -Token $token -Body @{
            category_id = $category.category_id; title = $packTitle }).game_pack
}
$questionsPath = "/v1/catalog/game-packs/$($pack.game_pack_id)/questions"
if (-not (Invoke-LocalCloud GET $questionsPath -Token $token).entries) {
    $questions = @(
        @{ prompt = 'Cái bật lửa tiếng Anh là gì?'; answer = 'LIGHTER'; display_pattern = 'L_G____' }
        @{ prompt = 'Cái ghế tiếng Anh là gì?'; answer = 'CHAIR'; display_pattern = 'C___R' }
        @{ prompt = 'Cái cửa tiếng Anh là gì?'; answer = 'DOOR'; display_pattern = 'D__R' }
    )
    foreach ($question in $questions) {
        $rules = @{ question_type = 'exact_word'; duration_ms = 10000; base_score = 100; difficulty = 'normal'; is_enabled = $true }
        Invoke-LocalCloud POST $questionsPath -Token $token -Body @{ question = $question + $rules } | Out-Null
    }
}

$published = (Invoke-LocalCloud POST "/v1/catalog/game-packs/$($pack.game_pack_id)/publish" -Token $token -Body @{}).published_version
Write-Output "Đã phát hành '$packTitle' version $($published.game_pack_version)"
