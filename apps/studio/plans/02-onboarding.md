# 08.02 — Onboarding và preflight

- [x] Đăng nhập/activate device. Đăng nhập trên trang quản lý tài khoản; Studio nhận mã kích hoạt ([08.02c](./02c-device-activation-client.md), [08.02d](./02d-device-activation-desktop.md)).
- [ ] Kết nối platform.
- [x] Kiểm tra OBS và Browser Source ([08.02r](./02r-obs-browser-source-connection.md), [08.02t](./02t-obs-playback-preflight.md)).
- [x] Test overlay và audio ([08.02s](./02s-obs-overlay-audio-test.md)).
- [x] Chọn game pack đã tải.
- [x] Tải game pack từ catalog Cloud trong cửa sổ Studio ([08.02o](./02o-cloud-pack-download.md)).
- [x] Preflight checklist có blocker/warning.

[08.02a](./02a-preflight-checklist.md) đã kiểm phân loại và hiển thị checklist trong desktop.
[08.02b](./02b-start-session-preflight.md) nối checklist vào readiness và đường xử lý lệnh bắt đầu phiên.
[08.02c](./02c-device-activation-client.md) triển khai client kích hoạt theo Cloud API v1.
[08.02d](./02d-device-activation-desktop.md) nối client vào cửa sổ Studio và lưu credential trong Windows Credential Manager.
[08.02e](./02e-package-verification.md) xác minh content package trước khi activate, phần đầu của mục chọn/download game pack.
[08.02f](./02f-verified-package-cache.md) ghi gói đã xác minh vào cache SQLite và kiểm Engine đọc lại sau reopen.
[08.02g](./02g-resumable-package-download.md) tải manifest đã ký và tiếp tục tải từng file theo Range.
[08.02h](./02h-cloud-catalog-page.md) đọc trang catalog Cloud và nhận diện cursor hết hạn.
[08.02i](./02i-catalog-checkpoint.md) áp dụng trang và lưu cursor nguyên tử, giữ dấu thu hồi qua tải lại.
[08.02j](./02j-local-pack-picker.md) chọn version đã tải trên desktop và kiểm lựa chọn trong preflight.
[08.02k](./02k-staged-package-install.md) nối catalog với lượt tải có thể tiếp tục và ghi cache ở native runtime.
[08.02l](./02l-device-token-refresh.md) gọi refresh thiết bị theo hợp đồng xoay vòng token.
[08.02m](./02m-desktop-device-token-rotation.md) lưu token sau xoay vòng trong Credential Manager và thử lại lệnh đồng bộ catalog.
[08.02n](./02n-cloud-catalog-browser.md) hiển thị catalog đã đồng bộ và trạng thái từng phiên bản trong cửa sổ Studio.
[08.02o](./02o-cloud-pack-download.md) tải gói đã ký qua IPC và cập nhật hai danh sách sau khi cài.
[08.02p](./02p-cloud-pack-offline.md) kiểm dùng gói đã cài qua Local API và khôi phục phiên pin đúng version sau khi Cloud dừng.
[08.02q](./02q-obs-browser-source-setup.md) cấp và sao chép URL Browser Source qua host Windows.
[08.02r](./02r-obs-browser-source-connection.md) kiểm Browser Source đã bắt tay với Local API và báo khi mất kết nối.
[08.02s](./02s-obs-overlay-audio-test.md) sao chép URL mẫu hình và âm riêng cho scene thử trong OBS.
[08.02t](./02t-obs-playback-preflight.md) ghi xác nhận hình và âm vào preflight trong thời gian nguồn còn kết nối.
[08.02u](./02u-isolated-simulator-mode.md) bật nguồn Simulator trong hồ sơ thử và giữ kết nối nền tảng live theo kế hoạch 09.
[08.02v](./02v-studio-simulator-cli-round.md) kiểm Event Simulator CLI gửi một vòng thử qua runtime Studio và khôi phục điểm từ SQLite.
[08.02w](./02w-simulator-session-controls.md) bắt đầu và kết thúc phiên thử từ cửa sổ Studio.
[08.02x](./02x-simulator-round-scenario.md) chạy một vòng với câu trả lời giả lập từ cửa sổ Studio và hiển thị kết quả Engine đã lưu.

## Nghiệm thu

- Không start session khi thiếu connector hoặc pack.
- Voice lỗi chỉ warning nếu fallback hoạt động.

## Tài liệu liên quan

- [Studio plan](../PLAN.md)
- [OBS Integration plan](../../../crates/obs-integration/PLAN.md)
- [Voice fallback](../../../crates/voice-runtime/plans/05-fallback.md)
