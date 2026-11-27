# 08.02 — Onboarding và preflight

- [ ] Đăng nhập/activate device.
- [ ] Kết nối platform.
- [ ] Kiểm tra OBS và Browser Source.
- [ ] Test overlay và audio.
- [ ] Chọn/download game pack.
- [x] Preflight checklist có blocker/warning.

[08.02a](./02a-preflight-checklist.md) đã kiểm phân loại và hiển thị checklist trong desktop.
[08.02b](./02b-start-session-preflight.md) nối checklist vào readiness và đường xử lý lệnh bắt đầu phiên.
[08.02c](./02c-device-activation-client.md) triển khai client kích hoạt theo Cloud API v1.

## Nghiệm thu

- Không start session khi thiếu connector hoặc pack.
- Voice lỗi chỉ warning nếu fallback hoạt động.

## Tài liệu liên quan

- [Studio plan](../PLAN.md)
- [OBS Integration plan](../../../crates/obs-integration/PLAN.md)
- [Voice fallback](../../../crates/voice-runtime/plans/05-fallback.md)
