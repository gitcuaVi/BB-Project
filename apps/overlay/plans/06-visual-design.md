# 07.06 — Giao diện Overlay

- [x] Font đóng gói cùng Overlay, có chữ số đều nhau và đủ dấu tiếng Việt.
- [x] Mọi chữ nằm trên nền riêng, đọc được trên bất kỳ hình live nào phía sau.
- [x] Câu hỏi dài nhất contract cho phép vẫn hiện đủ khi đang nhận đáp án.
- [x] Khi công bố: ô chữ lật ra đáp án, lựa chọn đúng nổi lên, người thắng có ảnh đại diện.
- [x] Phiên chờ, tạm dừng và kết thúc có nội dung riêng ([ADR 0013](../../../docs/decisions/0013-session-lifecycle-engine.md)).
- [x] Không còn dòng chat bị cắt ngang.

## Phạm vi

Chỉ đổi cách trình bày. Overlay vẫn chỉ render state, không tính điểm, không đổi contract và không đổi CSP.

## Kết quả (2026-12-24)

- **Màu có nghĩa cố định:** xanh mint là đang nhận đáp án và câu đúng, vàng là điểm và người thắng, san hô là hết giờ. Bốn chữ cái A–D dùng màu khác ba màu này. Token nằm trong `src/styles/theme.css`.
- **Font Baloo 2** nằm trong `public/fonts`, Local API phục vụ như các tệp khác của bundle. [ADR 0060](../../../docs/decisions/0060-bundled-font.md)
- **Cỡ chữ theo chỗ còn lại:** `src/layout/questionFit.ts` chọn cỡ lớn nhất mà cả thẻ câu hỏi vẫn vừa. Câu ngắn được chữ 100 px; câu 300 ký tự với bốn nhãn 120 ký tự còn 34 px cho câu hỏi và 26 px cho nhãn, nhưng không mất chữ nào. Chỉ khi văn bản dài tối đa mà lại toàn chữ in hoa, chữ Hán hoặc emoji thì chữ mới nhỏ hơn nữa. Bề rộng chữ trong `src/layout/textMetrics.ts` đo từ font thật; các số trong `questionFit.ts` phải khớp với `question.css`.
- **Ô chữ gợi ý** (`src/layout/patternFit.ts`) dài tới 100 ký tự vẫn đọc được trên điện thoại: câu ca dao 88 ký tự có ô 46 px, kèm ảnh thì 40 px. Từ ngắn nằm liền một hàng, các hàng dài gần bằng nhau. Câu hỏi nhường cỡ chữ trước khi ô nhỏ hơn 0,7 lần chữ câu hỏi.
- **Đồng hồ** nói rõ cần gõ gì ("Chỉ gõ A, B, C hoặc D"), vì Domain chỉ tính bình luận đúng bằng đáp án. Lúc đếm ngược ghi "chưa nhận đáp án". Số câu trả lời lấy từ `accepted_comment_count`.
- **Khi công bố:** ô trống lật ra chữ cái của đáp án, lựa chọn đúng có thêm dấu tích để không chỉ báo bằng màu. Đáp án và giải thích hiện đủ. Đáp án không khớp độ dài với gợi ý thì ô chữ giữ nguyên. Thẻ kết quả cần nhiều chỗ thì ô chữ nhỏ lại; dưới 32 px thì bỏ ô, vì đáp án đã ghi ngay bên dưới (`src/layout/resultFit.ts`).
- **Giữa các vòng:** "Trò chơi sắp bắt đầu", "Câu tiếp theo sắp bắt đầu", "Tạm dừng", "Kết thúc" kèm người đứng đầu.
- **Effect** xếp chung một hàng cạnh nhãn giọng AI. "Hết giờ!" và "Nhanh nhất!" thường trùng nhau, nên trước đó nhãn cũ che điểm trong bảng xếp hạng.
- **Chat và bảng xếp hạng** chỉ hiện hàng trọn vẹn: hàng thiếu chỗ tràn sang cột bên phải, ngoài khung. Bảng xếp hạng còn co theo số hàng nhờ hàm `round()` của CSS; OBS 28–30 (Chromium 103) chưa có hàm này nên bảng có thể thừa một dải trống dưới hàng cuối.
- **Tên trống:** contract cho phép tên rỗng, và có người đặt tên toàn ký tự không thấy được. Overlay ghi "Người xem" thay cho dòng trống.
- **Trang kiểm thử OBS** dùng cùng theme, chữ theo cạnh ngắn của khung hình và thêm bốn góc để thấy khung bị cắt.

### Làm phẳng giao diện (2026-12-28)

- **Thẻ phẳng, viền mảnh** thay cho gờ bóng. Viền giữ thẻ tách khỏi hình live tối.
- **Ô chữ cái A–D và số câu** dùng nền nhạt, để câu hỏi và đồng hồ nổi nhất.
- **Khi công bố, nền mint chỉ còn ở lựa chọn hoặc ô chữ đúng.** Thẻ kết quả ghi đáp án bằng chữ mint trên nền tối, nên người thắng màu vàng là điểm nhấn. Đáp án vẫn hiện đủ.

- **Dấu tiếng Việt không bị khung cắt mất.** Dòng chữ rút gọn bằng dấu … có khung cắt sát dòng, nên dấu ngã của "Nguyễn" từng mất nửa trên ở tên người thắng. Token `--accent-room` nới khung bằng đệm kèm lề âm, bố cục giữ nguyên.

### Kiểm chứng

- [layout.browser.test.tsx](../tests/layout.browser.test.tsx) đọc đúng các tệp CSS mà `main.tsx` nạp, dùng font đóng gói và đo 38 trạng thái, gồm các trường hợp dài nhất contract cho phép và chữ rộng (in hoa, chữ Hán, emoji). Test báo lỗi khi chữ bị rút gọn, hàng hoặc dòng chat bị cắt, ảnh câu hỏi thấp hơn 240 px, effect che nội dung, nhãn cảm ơn mất tên người tặng, từ 14 chữ cái bị ngắt đôi, các hàng ô chữ dài ngắn quá lệch nhau, hoặc nét của chữ cao và thấp nhất (Ễ, Ặ) vượt khung cắt.
- Ngày 2026-12-28 chạy trong OBS 31.1.2 bằng bản portable: ba bài [15.02b](../../../tests/plans/03-obs-browser-source.md) đạt với giao diện phẳng; đã xem ảnh chụp từ Browser Source ở câu ô chữ, câu lựa chọn và màn kết quả.
- [presentation.test.tsx](../tests/presentation.test.tsx) và [questionFit.test.ts](../tests/questionFit.test.ts) kiểm nội dung theo trạng thái và phép tính cỡ chữ.

## Tài liệu liên quan

- [Overlay plan](../PLAN.md)
- [07.01 — Layout](./01-layout.md)
- [07.03 — Question và timer](./03-question-timer.md)
- [07.04 — Chat và leaderboard](./04-chat-leaderboard.md)
- [07.05 — Audio và effects](./05-audio-effects.md)
