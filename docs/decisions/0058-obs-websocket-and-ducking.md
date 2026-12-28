# 0058 — OBS WebSocket chỉ loopback và ducking có journal khôi phục

## Bối cảnh

Kế hoạch tổng ([mục 12](../../LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md)) coi OBS WebSocket là tùy chọn để kiểm tra OBS, chuyển scene, bật/tắt nguồn overlay và giảm nhạc nền khi voice phát. Hai ràng buộc: không tự bắt đầu livestream khi chưa có xác nhận, và nếu Studio chết giữa lúc giảm nhạc thì nhạc không được kẹt ở mức thấp.

## Quyết định

1. **Crate `obs-integration` độc lập.** Không import Domain, Engine, Local API hay Voice Runtime. Studio nối các bên. Phụ thuộc mới ở runtime: `tokio-tungstenite` và `futures-util` (đã có trong workspace qua Local API và Studio), `sha2` và `base64` (đã có).
2. **Chỉ loopback.** `ObsEndpoint` từ chối mọi host không phải `localhost` hoặc IP loopback. Mật khẩu và lệnh điều khiển không đi qua mạng. OBS ở máy khác cần một quyết định riêng.
3. **Xác thực theo OBS WebSocket v5.** `base64(sha256(base64(sha256(password + salt)) + challenge))`. Mật khẩu là secret write-only như các khóa khác: `Debug` không in giá trị, lỗi không chứa mật khẩu. Server không yêu cầu auth thì mật khẩu không được gửi. Lỗi phân biệt `obs_auth_required` và `obs_auth_failed` (close code 4009).
4. **Không có lệnh start/stop stream hay recording.** API chỉ có version, scene hiện tại, đổi scene, bật/tắt nguồn trong scene và đọc/ghi âm lượng input. Có test kiểm các request đã gửi không chứa `Stream` hoặc `Record`. Bật record hay stream, nếu cần, là work package riêng với xác nhận của người vận hành.
5. **Một request tại một thời điểm, có hạn thời gian.** Phản hồi khớp `requestId`; event và phản hồi muộn của request đã hết hạn bị bỏ qua. Không đăng ký event (`eventSubscriptions = 0`). Message tối đa 1 MiB.
6. **Ducking ghi journal trước khi đổi âm lượng.** `Ducker` đọc âm lượng gốc (dB), ghi `{input, original_db}` bằng ghi tạm rồi đổi tên, sau đó mới hạ nhạc. `restore` đặt lại mức gốc rồi xóa journal.
   - Gọi `duck` lặp lại không ghi đè mức gốc bằng mức đã hạ.
   - Journal còn lại từ lần chạy trước được nạp khi mở; gọi `restore` ngay khi khởi động sẽ sửa nhạc bị kẹt.
   - Lỗi OBS khi khôi phục giữ journal để thử lại.
   - Nhạc vốn nhỏ hơn mức đích thì không đổi và không ghi journal.
   - Đổi sang input khác thì khôi phục input cũ trước.
7. **Mức gốc có thể bị người vận hành chỉnh tay trong lúc đang giảm.** `restore` vẫn đặt lại mức đã lưu. Đây là đánh đổi chấp nhận được; giá trị gốc nằm trong journal nên không đoán.

## Phương án đã cân nhắc

- **Gọi `SetInputMute`:** nhạc biến mất hẳn, không phải ducking.
- **Lưu mức gốc chỉ trong bộ nhớ:** crash làm nhạc kẹt thấp. Không chọn.
- **Cho phép OBS ở máy khác:** mở bề mặt mạng cho mật khẩu và điều khiển. Hoãn.
- **Đăng ký event OBS để theo dõi scene:** thêm trạng thái cần đồng bộ; chẩn đoán Browser Source đã có qua Local API ([08.02r](../../apps/studio/plans/02r-obs-browser-source-connection.md)). Hoãn.

## Hệ quả

- Studio nối ở [11.05](../../crates/obs-integration/plans/05-studio-wiring.md). Ducking không quan sát từng voice job mà bám `StateStream::announcing()`, tín hiệu bật khi vòng ở trạng thái `announcing`. Mọi cách voice kết thúc đều đưa vòng ra khỏi trạng thái này, nên không cần một điểm quan sát vòng đời voice riêng. Đổi lại nhạc nhỏ lại từ lúc kết quả chốt, trước khi Overlay báo bắt đầu phát.
- Studio tự nối lại khi OBS mất kết nối: nhịp kiểm tra định kỳ, chờ tăng dần từ 1 đến 30 giây, và mỗi lần nối lại đều sửa mức âm lượng theo journal trước khi theo dõi tiếp. Chỉ kết nối đã từng thành công mới được nối lại; lỗi của lần bấm đầu tiên báo thẳng cho người dùng.
- Mật khẩu OBS là `SecretKind::ObsWebSocketPassword`, ghi một chiều như khóa OpenAI. Cổng, tên nguồn nhạc và mức giảm nằm ở tệp JSON trong thư mục dữ liệu, không vào SQLite.
- Test trong CI dùng OBS giả lập giao thức. Test `obs_real` của Studio runtime chạy với OBS thật trên máy có OBS, đạt với bản 31.1.2 (2026-12-28).

## Trạng thái

Chấp nhận cho 11.02 và lõi của 11.03 (2026-12-21).

## Tài liệu liên quan

- [Module OBS Integration](../../crates/obs-integration/PLAN.md)
- [11.05 — Nối vào Studio](../../crates/obs-integration/plans/05-studio-wiring.md)
- [ADR 0053 — Secret write-only](./0053-studio-write-only-secrets.md)
- [ADR 0029 — Mute voice runtime](./0029-runtime-voice-mute-control.md)
