# Chạy Studio ở local và chơi thử một vòng

Dành cho người phát triển muốn mở Studio trên máy mình và chơi trọn một vòng mà không cần Cloud, YouTube hay OBS. Chỉ dùng hồ sơ **Simulator**; hồ sơ Live không bị đụng tới.

## Yêu cầu

- Windows 10/11, Rust stable đủ mới cho `rust-version` trong `Cargo.toml` gốc (edition 2024), Node.js để build Overlay.
- OBS (tùy chọn) nếu muốn xem Overlay như khi live.

## 1. Build

Chạy ở thư mục gốc repo:

```powershell
# Overlay: Studio đóng gói apps/overlay/dist vào app
cd apps\overlay; npm ci; npm run build; cd ..\..

# Studio (host Tauri nằm ngoài workspace gốc)
cargo build --manifest-path apps\studio\src-tauri\Cargo.toml
```

## 2. Cài bộ câu hỏi mẫu

Studio chỉ nhận bộ câu hỏi đã ký. Công cụ `live-quiz-dev-pack` cài bộ mẫu "Đồ vật trong nhà" (3 câu) qua đúng bước kiểm chữ ký và lưu cache như gói tải từ Cloud, rồi chọn sẵn bộ đó cho hồ sơ Simulator:

```powershell
# Thoát Studio trước: công cụ từ chối ghi khi Studio đang giữ hồ sơ.
cargo run -p live-quiz-dev-pack
```

- Mặc định ghi vào `%LOCALAPPDATA%\com.livequizstudio.desktop\simulator\local.sqlite`. Dùng `--data-root <thư mục>` để chọn thư mục khác.
- Chạy lại nhiều lần không sao: bộ đã có thì chỉ chọn lại.
- Bộ mẫu là fixture hợp đồng `contracts/fixtures/scenarios/package-verification/valid-package-activates.json`, ký bằng khóa fixture. Công cụ chỉ tin khóa đó cho riêng lần cài này; danh sách khóa mà app Studio tin không đổi.

## 3. Mở Studio và chơi

```powershell
apps\studio\src-tauri\target\debug\live-quiz-studio.exe --simulator
```

1. Studio chạy dưới khay hệ thống; bấm biểu tượng để mở cửa sổ. Tiêu đề có chữ **Simulator**.
2. Menu khay → **Kiểm tra trước buổi live**: "Nguồn thử Simulator" và "Bộ câu hỏi" phải **Đạt**. Giọng đọc và OBS chỉ cảnh báo, không chặn.
3. Ở màn hình **Điều khiển**, trong panel **Phiên thử Simulator**, bấm **Bắt đầu phiên thử**.
4. Nhập câu trả lời giả lập rồi bấm **Chạy vòng thử**. Kết quả hiện số câu trả lời nhận được, số người đúng và event lặp bị bỏ qua.
   Muốn tự điều khiển từng bước: dùng panel **Điều khiển vòng** hoặc phím tắt khi cửa sổ Studio đang được chọn: Ctrl+1 chuẩn bị, Ctrl+2 bắt đầu, Ctrl+3 đóng nhận đáp án, Ctrl+4 bỏ qua, Ctrl+5 đọc lại, Ctrl+6 hủy giọng đọc, Ctrl+M dừng giọng khẩn cấp.
5. Bấm **Xem trước Overlay** để xem câu hỏi, đồng hồ và kết quả. Muốn xem trong OBS: màn hình **Kết nối** → panel **OBS Browser Source** → **Sao chép URL cho OBS**, rồi thêm vào OBS.
6. Muốn nhiều người chơi giả cùng lúc: dùng [Event Simulator](../../tools/event-simulator/README.md).

## Biến môi trường hay dùng

| Biến | Tác dụng |
|---|---|
| `LQS_TTS_VOICE` | Tên giọng Windows để đọc người thắng; `off` chỉ dùng chime. Không đặt thì Studio tự tìm giọng `vi-VN`. |
| `LIVE_QUIZ_CLOUD_ORIGIN` | Địa chỉ Cloud (bắt buộc `https://`). Ghi đè địa chỉ đóng sẵn lúc build. Không cần cho chơi thử local; xem [Chạy Cloud ở local](./LOCAL_CLOUD.md). |
| `LQS_YOUTUBE_CLIENT_ID`, `LQS_YOUTUBE_CLIENT_SECRET` | OAuth client YouTube, chỉ cần cho hồ sơ Live. |

## Khi gặp lỗi

- "Studio đang chạy với hồ sơ Simulator": thoát Studio từ menu khay (**Thoát Studio**) rồi chạy lại công cụ.
- Preflight vẫn báo **Bộ câu hỏi — Cần xử lý**: kiểm Studio có mở với `--simulator` không. Bộ mẫu chỉ nằm trong hồ sơ Simulator.
- Nhật ký Studio: `%LOCALAPPDATA%\com.livequizstudio.desktop\simulator\logs\studio.log` (menu khay → **Vị trí nhật ký**).
- Xóa sạch hồ sơ thử: thoát Studio rồi xóa thư mục `simulator` ở trên.

## Tài liệu liên quan

- [Checklist nghiệm thu OBS và giọng tiếng Việt](./ACCEPTANCE_OBS_VOICE.md)
- [Hồ sơ Simulator (ADR 0048)](../decisions/0048-studio-simulator-profile.md)
- [Event Simulator](../../tools/event-simulator/README.md)
- [Studio plan](../../apps/studio/PLAN.md)
