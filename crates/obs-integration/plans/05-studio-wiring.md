# 11.05 — Nối OBS Integration vào Studio

Trạng thái: hoàn tất phần Studio (2026-12-21), kiểm bằng OBS giả lập giao thức và Engine thật; `ObsLink` đã chạy với OBS thật (2026-12-28). Crate nền: [ADR 0058](../../../docs/decisions/0058-obs-websocket-and-ducking.md).

## Kết quả

- [x] `SecretKind::ObsWebSocketPassword`: nhập từ cửa sổ, lưu trong Windows Credential Manager, không đọc ngược; chỉ lệnh native đọc để xác thực.
- [x] Lệnh `obs_status`, `obs_settings`, `connect_obs`, `disconnect_obs` và capability `obs-link`. Không có lệnh nào bắt đầu hay dừng stream, và không lệnh nào trả mật khẩu.
- [x] Cài đặt không bí mật (cổng, tên nguồn nhạc nền, mức giảm dB) lưu ở `obs-settings.json` trong thư mục dữ liệu của hồ sơ, ghi tạm rồi đổi tên và kiểm lại khi đọc. Không dùng migration SQLite vì đây không phải dữ liệu của phiên.
- [x] **Tín hiệu "đang công bố".** `StateStream::announcing()` (Local API) là `watch<bool>` bật khi vòng ở `announcing` và tắt khi vòng rời trạng thái đó hoặc phiên đóng. Ducking bám theo tín hiệu này thay vì quan sát từng voice job, nên mọi cách voice kết thúc đều khôi phục nhạc: phát xong, lỗi, quá hạn, hủy, mute khẩn cấp, đóng phiên. Hệ quả: nhạc nhỏ lại từ lúc kết quả chốt (đang tổng hợp giọng), không phải từ lúc Overlay báo bắt đầu phát.
- [x] `ObsLink` (Studio runtime): kết nối, kiểm nguồn nhạc nền tồn tại (`obs_input_not_found`), sửa mức âm lượng còn sót từ journal ngay khi kết nối, rồi theo tín hiệu. Mất kết nối OBS giữa chừng thì ngừng theo dõi, báo `restore_pending` và giữ journal.
- [x] Khi Studio khởi động, nếu còn journal và có cài đặt đã lưu, Studio thử kết nối một lần để khôi phục âm lượng (`recover_pending_duck`). Không có journal thì không chạm OBS.
- [x] Khi thoát, `restore_on_exit` khôi phục nhạc trước khi dừng runtime, chờ tối đa 10 giây.
- [x] Panel "Kết nối OBS" trong cửa sổ Studio với trạng thái, lỗi có hướng dẫn tiếng Việt và cảnh báo khi nhạc có thể còn nhỏ.
- [x] Preflight giữ nguyên: OBS WebSocket là tùy chọn nên chỉ hiển thị trạng thái ở panel, không chặn bắt đầu phiên.
- [x] Sửa lỗi có từ trước: `tauri.conf.json` chưa liệt kê capability `secrets` và `public-settings`, nên cửa sổ không gọi được `save_secret` và các lệnh cài đặt. Nay đã liệt kê cùng `obs-link`.

## Tự nối lại (2026-12-21)

- [x] `ObsLink` có vòng giám sát (`Supervisor`) sở hữu kết nối. Nhịp kiểm tra (mặc định 10 giây) phát hiện kết nối chết ngay cả khi nhàn rỗi, nên không phải đợi đến lúc cần hạ nhạc mới biết.
- [x] Mất kết nối thì thử lại sau 1 giây, gấp đôi sau mỗi lần thất bại, tối đa 30 giây (`ReconnectPolicy`). Trạng thái báo `is_reconnecting`.
- [x] Mỗi lần nối lại thành công đều kiểm nguồn nhạc và sửa mức âm lượng còn sót từ journal, nên một vòng kết thúc trong lúc OBS vắng mặt vẫn được trả nhạc về mức cũ ngay khi OBS quay lại. Nếu đang công bố lúc nối lại thì hạ nhạc ngay.
- [x] Lần kết nối đầu tiên do người dùng bấm vẫn báo lỗi ngay cho cửa sổ và không tự thử lại ngầm. Chỉ kết nối đã từng thành công mới tự nối lại. "Ngắt kết nối" dừng hẳn việc nối lại.
- Mật khẩu được giữ trong bộ nhớ của tác vụ giám sát suốt thời gian kết nối để nối lại; nó không rời tác vụ này và không được xóa bộ nhớ khi hủy.

## Rà soát bảo mật (2026-12-21)

Không có lỗi CRITICAL hay HIGH. Đã sửa: journal được giới hạn 4 KiB và kiểm tên input khi đọc; journal hỏng hoặc bị sửa được cách ly sang `.corrupt` thay vì chặn mọi lần kết nối; khôi phục tự động lúc khởi động chỉ chạm nguồn nhạc đã cài, journal trỏ input khác chờ người dùng bấm kết nối; `sync_all` trước khi đổi tên tệp; chuỗi phiên bản OBS bị cắt còn 32 ký tự; endpoint chỉ nhận địa chỉ loopback dạng số, không nhận tên `localhost`.

## Chạy với OBS thật (2026-12-28)

[obs_real.rs](../../../apps/studio/runtime/tests/obs_real.rs) mở một bản sao OBS tạm có mật khẩu và nguồn nhạc `Music` phát âm đều, rồi điều khiển `ObsLink` như Studio. Đạt với OBS 31.1.2:

- Sai mật khẩu, thiếu mật khẩu và sai tên nguồn đều báo đúng lỗi, mức nhạc không đổi.
- Mức nhạc đi từ −10 dB xuống −25 dB sau khoảng 5 ms và về mức gốc sau khoảng 2 ms. Tín hiệu trên mixer giảm đúng 15 dB (−16,0 xuống −31,0 dB).
- Ba lần công bố liên tiếp không làm trôi mức gốc, kể cả khi fader bị kéo giữa chừng. Fader ở mức im lặng thì giữ nguyên.
- Bỏ `ObsLink` giữa lúc đang giảm, như khi Studio bị tắt đột ngột: `recover_pending_duck` trả nhạc về mức gốc.
- OBS bị tắt giữa lúc đang giảm rồi mở lại với mức nhạc đã hạ: Studio tự nối lại sau khoảng 1 giây và trả nhạc về mức gốc.

```powershell
$env:LQS_TEST_OBS_ROOT = 'C:/Program Files/obs-studio'
cargo test -p live-quiz-studio-runtime --test obs_real lowers_ --locked -- --ignored --nocapture
```

Bài test phát tín hiệu công bố trực tiếp. Phần cửa sổ Studio, Credential Manager và nghe bằng tai vẫn theo checklist.

## Giới hạn đã biết

- Studio gửi phản hồi xác thực (đã băm theo salt) tới bất kỳ tiến trình nào đang lắng nghe ở cổng đã cấu hình trên máy này. Đây là bản chất của giao thức OBS: hãy đặt mật khẩu WebSocket mạnh.

- Chỉ giảm một nguồn nhạc nền, mức giảm cố định theo cài đặt.
- Nếu người vận hành chỉnh tay âm lượng khi đang giảm, lúc khôi phục sẽ về mức đã lưu ([ADR 0058](../../../docs/decisions/0058-obs-websocket-and-ducking.md), mục 7).

## Nghiệm thu

- [x] Kill Studio khi đang giảm nhạc: lần mở sau nhạc về mức gốc (test journal và `recover_pending_duck`).
- [x] OBS tắt giữa chừng: vòng chơi và voice vẫn chạy; nhạc được khôi phục khi kết nối lại.
- [x] Tín hiệu theo vòng thật của Engine: bật khi công bố, tắt khi hủy voice (test lifecycle).
- [x] Không có đường nào gọi start/stop stream hay recording.
- [x] `ObsLink` với OBS thật: test `obs_real` ở trên.
- [ ] Thử từ cửa sổ Studio với OBS thật, có người nghe: theo [checklist nghiệm thu](../../../docs/operations/ACCEPTANCE_OBS_VOICE.md), phần B.

## Tài liệu liên quan

- [Module OBS Integration](../PLAN.md)
- [Checklist nghiệm thu OBS và giọng tiếng Việt](../../../docs/operations/ACCEPTANCE_OBS_VOICE.md)
- [ADR 0058](../../../docs/decisions/0058-obs-websocket-and-ducking.md)
- [Studio plan](../../../apps/studio/PLAN.md)
- [Voice Runtime plan](../../voice-runtime/PLAN.md)
