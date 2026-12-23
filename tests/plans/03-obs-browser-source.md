# 15.02b — Nghiệm thu audio qua OBS Browser Source

- [x] Mở OBS portable với scene và SQLite tạm, dùng bundle Overlay production.
- [x] Kiểm Browser Source dựng được hình, Engine nhận ACK cho clip offline và OBS đo được tín hiệu trên input Browser Source.
- [x] Đo lại tín hiệu cho replay sau khi mixer đã về mức im lặng.
- [x] Xác nhận kích thước gốc của ảnh chụp từ Browser Source ở 1080×1920 và 720×1280.

Đã chạy đạt trên Windows với OBS Studio 31.1.2 ở cả hai độ phân giải. Bài test chụp PNG tại kích thước gốc, chờ SQLite ghi `completed` và nhận peak lớn hơn 0,01 từ chính input Browser Source trong OBS. Đồng hồ Engine chưa tới deadline voice. Đo tại mixer OBS. Kiểm thiết bị nghe, đầu ra stream và soak bốn giờ vẫn là các bước nghiệm thu riêng.

Để chạy lại, build Overlay bằng `npm run build` trong `apps/overlay` rồi chạy từ repo root trong phiên desktop Windows. CI biên dịch và lint bài test trên Windows.

```powershell
$env:LQS_TEST_OBS_ROOT = 'C:/Program Files/obs-studio'
cargo test -p live-quiz-local-api --test obs_voice obs_browser_source_outputs_audio_and_acknowledges_original_and_replay --locked -- --ignored --test-threads=1
```

Bài test sao chép OBS sang thư mục tạm và chạy với `--portable`. WebSocket test có mật khẩu ngẫu nhiên và được truy cập từ loopback. Scene và Browser Source được tạo trong bản portable, chỉ phục vụ bài test. Bài test đo mixer qua `InputVolumeMeters`. Khi xong, test tắt OBS cùng các tiến trình trình duyệt của nó rồi xóa thư mục tạm, và báo lỗi nếu không xóa được. Chi tiết ở [15.03a](./04-obs-soak.md).

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Overlay audio](../../apps/overlay/plans/05-audio-effects.md)
- [Tham số khởi động OBS](https://obsproject.com/kb/launch-parameters)
- [OBS WebSocket InputVolumeMeters](https://github.com/obsproject/obs-websocket/blob/master/docs/generated/protocol.md#inputvolumemeters)
- [OBS WebSocket GetSourceScreenshot](https://github.com/obsproject/obs-websocket/blob/master/docs/generated/protocol.md#getsourcescreenshot)
