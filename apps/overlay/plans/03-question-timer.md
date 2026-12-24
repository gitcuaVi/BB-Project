# 07.03 — Question và timer

- [x] Render question type exact-word/multiple-choice/image-word.
- [x] Render display pattern theo ký tự.
- [x] Timer dựa trên absolute local deadline, không đếm bằng interval tích lũy.
- [x] Animation countdown và hết giờ.
- [x] Trạng thái preparing/scoring/showing result.

## Nghiệm thu

- Timer không lệch đáng kể sau browser throttling ngắn.
- Không lộ đáp án trước SHOWING_RESULT.

## Kết quả

- **`QuestionPanel`:**
    - Hiển thị topic, prompt, ô chữ gợi ý (`DisplayPattern`, tách theo grapheme), lựa chọn A–D.
    - Ảnh `image_word` chỉ tải qua Local API (`../assets/<id>`, route [05.01d](../../../crates/local-api/plans/01d-question-images.md)), không tải URL ngoài.
    - Lúc PREPARING chỉ hiện số thứ tự câu và "Đang chuẩn bị câu hỏi…".
- **Timer:**
    - `src/timer/deadline.ts` tính thời gian còn lại = `ends_at_monotonic_ms` − (server time của message + thời gian local đã trôi). Mỗi frame tính lại, không trừ dần.
    - `TimerBar` là component duy nhất rerender theo frame (`requestAnimationFrame`).
    - Màu riêng cho countdown, đổi đỏ và nảy theo từng giây ở 3 giây cuối, dừng ở 0.
    - Test throttling: không có frame trong 5 giây, frame kế tiếp vẫn đúng tới từng ms.
- **`RoundStatus`:** SCORING hiện "Hết giờ! Đang chấm…". ANNOUNCING/SHOWING_RESULT hiện:
    - đáp án; câu trắc nghiệm hiện cả chữ cái và nhãn, ví dụ `B · Canberra`,
    - người "được hệ thống ghi nhận đúng nhanh nhất" kèm số giây và điểm,
    - số người đúng / tham gia,
    - giải thích.
- **Không lộ đáp án:** question view của contract không có field đáp án, và `round.result` chỉ có từ ANNOUNCING. Validator của overlay từ chối snapshot nhét `answer` vào round (có test). Kết quả cũng không render trước ANNOUNCING (có test).
- **Text untrusted:** text từ nền tảng chỉ render dạng text. ESLint cấm `dangerouslySetInnerHTML`. Test với tên chứa `<img onerror>` không tạo phần tử `img`.
- **Nhãn công bố giọng AI** khi `voice.is_ai_voice_enabled`.

## Tài liệu liên quan

- [Overlay plan](../PLAN.md)
- [07.06 — Giao diện Overlay](./06-visual-design.md)
- [Round state plan](../../../crates/game-engine/plans/02-round-state.md)
- [TypeScript standards](../../../docs/standards/TYPESCRIPT.md)
