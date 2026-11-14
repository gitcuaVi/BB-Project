# 07.04 — Chat và leaderboard

- [x] Danh sách comment chọn lọc với bounded length.
- [x] Avatar fallback và image proxy policy.
- [x] Top N leaderboard.
- [x] Highlight người thắng và người vừa tăng hạng.
- [x] Escape user-generated text.

## Nghiệm thu

- Burst comment không làm tụt FPS kéo dài.
- Tên chứa HTML/script chỉ hiển thị dạng text.

## Kết quả

- **`ChatFeed`:**
    - State giữ tối đa 50 comment (`MAX_RECENT_COMMENTS`), DOM chỉ render 6 comment mới nhất. Mỗi dòng memo theo comment.
    - Comment `masked` (đáp án đúng chưa công bố) hiện "đã trả lời ✓", không có text.
    - Comment đúng được tô xanh theo `verdict` do Engine quyết định.
- **`LeaderboardPanel`:**
    - Top 5 theo đúng thứ tự Engine gửi; Overlay không sắp lại, không tính điểm.
    - Tô nổi người thắng vòng vừa công bố. Người tăng hạng (`rank < previous_rank`) có dấu ▲ và animation.
- **Chính sách ảnh avatar:**
    - Chỉ tải qua proxy Local API `../avatar?src=<url>`. CSP thu hẹp còn `img-src 'self' data:`, có `referrerPolicy="no-referrer"`.
    - Fallback chữ cái đầu (tách theo grapheme) khi ảnh lỗi hoặc quá 3 giây chưa tải xong.
    - Proxy cần làm ở Local API, đã thêm vào [05.01](../../../crates/local-api/PLAN.md).
- **Text untrusted:**
    - Tên và comment chứa `<script>`/`<img onerror>` chỉ hiện dạng text (có test).
    - ESLint cấm `dangerouslySetInnerHTML`.
- **Nghiệm thu "burst comment":** 1.000 delta `comment_added` liên tiếp → state đúng 50 comment, DOM đúng 6 dòng (có test). FPS thực tế trong OBS sẽ đo trong soak test 4 giờ của module.

## Tài liệu liên quan

- [Overlay plan](../PLAN.md)
- [Leaderboard plan](../../../crates/domain/plans/04-leaderboard.md)
- [Security rules](../../../docs/standards/CODING_STANDARDS.md)
