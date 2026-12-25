# Module plan: Studio Desktop

## Mục tiêu

Ứng dụng Tauri cho streamer cấu hình, kiểm tra và điều khiển toàn bộ buổi live.

## Work packages

1. [x] [Desktop shell](./plans/01-desktop-shell.md)
2. [~] [Onboarding và preflight](./plans/02-onboarding.md) — còn kết nối platform, chờ YouTube Connector 09
3. [x] [Live control](./plans/03-live-control.md)
4. [x] [Settings và secrets](./plans/04-settings-secrets.md)
5. [x] [Gói hỗ trợ (08.06)](./plans/05-support-bundle.md)
6. [x] [Giao diện Studio (08.07)](./plans/06-control-room.md)

- [x] [08.01a — Local runtime composition](./plans/01a-local-runtime.md)
- [x] [08.01b — Host Tauri trên Windows](./plans/01b-tauri-host.md)

## Nghiệm thu module

- Cài và chạy trên Windows target.
- Không để API key/token trong frontend bundle.
- Control UI phản ánh state từ Engine, không tự giả định state.

## Tài liệu liên quan

- [TypeScript standards](../../docs/standards/TYPESCRIPT.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [OBS Integration plan](../../crates/obs-integration/PLAN.md)
- [Hướng dẫn đọc code](../../docs/operations/READING_GUIDE.md)
