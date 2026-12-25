# Runbook sự cố khi vận hành

Dành cho người trực buổi live và người vận hành Cloud. Mỗi mục đi theo thứ tự: dấu hiệu, ảnh hưởng, việc làm ngay, rồi tìm nguyên nhân. Khi lỗi nằm trong code, xem [Bản đồ xử lý sự cố](./TROUBLESHOOTING_MAP.md).

**Nguyên tắc chung khi đang live**

- Không xóa `local.sqlite`, không cài lại Studio. Phiên dở dang được khôi phục từ file này.
- Vòng đang chạy không phụ thuộc Cloud. Cứ để vòng chạy xong rồi mới xử lý Cloud.
- Ghi lại giờ xảy ra và thông báo trên màn hình trước khi bấm thử lại.

## 1. Cloud không phản hồi

**Dấu hiệu:** Studio không đồng bộ được catalog, không tải hoặc kích hoạt được; `/up` không trả 200.

**Ảnh hưởng:** Bộ câu hỏi đã tải vẫn chơi được bình thường. Chỉ dừng việc kích hoạt máy mới, tải bộ mới và quản lý nội dung.

**Người trực live**

1. Chọn một bộ trong **Bộ câu hỏi đã tải** và chạy live như thường.
2. Không lấy mã kích hoạt mới và không kích hoạt lại máy đang dùng. Nếu Studio báo "Cloud chưa xác nhận kết quả", kiểm danh sách thiết bị trước khi dùng mã khác.

**Người vận hành Cloud**

1. Gọi `/up`. Endpoint này chỉ cho biết web còn chạy, không kiểm database.
2. Tìm lỗi trong log theo mức `ERROR`. Có `request_id` từ người dùng thì tìm `extra.request_id`; dòng access cùng ID cho biết đường dẫn và status.
3. Đối chiếu:

| Thấy | Nguyên nhân thường gặp | Xử lý |
|---|---|---|
| Không kết nối được, `/up` không trả lời | Container hoặc proxy dừng | Xem trạng thái container, chạy lại |
| 500 và `SQLSTATE` trong log | Database dừng, đầy đĩa hoặc chưa migrate | Kiểm PostgreSQL, rồi `php artisan migrate:status` |
| 503 khi phát hành hoặc lấy snapshot quyền | Thiếu `CORE_PACKAGE_SIGNING_KEY_ID` hoặc `CORE_PACKAGE_SIGNING_SEED` | Nạp lại từ secret manager. **Không tạo khóa mới**: Studio đang dùng không tin khóa đó |
| Nhiều người cùng bị 429 | `TRUSTED_PROXIES` sai nên mọi người bị tính chung IP của proxy | Đặt lại đúng IP/CIDR của proxy |
| 500 với "Package blob … is missing or corrupt" | Mất file trong kho package | Dừng phát hành, khôi phục theo [Sao lưu và khôi phục](./CLOUD_BACKUP.md) |

4. Vừa đổi bản thì quay lại image trước. Chỉ quay lại khi bản mới không có migration, hoặc migration đó tương thích ngược.

## 2. Lộ khóa ký hoặc token

1. Lộ `CORE_PACKAGE_SIGNING_SEED`: ngừng phát hành. Tạo khóa mới với `php artisan core:package-signing-key <key_id mới>`, phát hành bản Studio **chỉ** tin khóa mới, rồi phát hành lại các bộ đang dùng. Bản Studio cũ vẫn tin khóa đã lộ nên phải yêu cầu người dùng cập nhật.
2. Mất máy chạy Studio: thu hồi thiết bị qua `POST /v1/me/devices/{deviceId}/revoke`.
3. Lộ mật khẩu database hoặc `APP_KEY`: đổi giá trị trong secret manager và khởi động lại web cùng scheduler. Core API lưu token dạng băm, nên đổi `APP_KEY` không làm thiết bị mất kích hoạt. Audit log băm định danh bằng khóa này, nên dòng trước và sau khi đổi không so khớp được với nhau.

## 3. YouTube không đọc được chat

**Dấu hiệu:** mục **YouTube** trong phần **Tình trạng** (thấy ở mọi màn hình) có dấu **!**, hoặc panel **Đọc chat YouTube** hay **Nguồn live** ở màn hình **Điều khiển** báo lỗi, hoặc số bình luận không tăng khi chat vẫn chạy.

**Ảnh hưởng:** Câu trả lời mới không vào. Điểm và vòng đã chấm không mất.

| Studio báo | Việc làm |
|---|---|
| Mất kết nối, đang giới hạn tần suất, luồng chat bị ngắt | Chờ. Studio tự nối lại và bỏ qua bình luận lặp. Kiểm mạng nếu quá 2 phút |
| Hết hạn mức hôm nay | Studio thử lại mỗi 15 phút. Hạn mức đặt lại lúc nửa đêm giờ Thái Bình Dương, nên thường không kịp trong buổi. Báo khán giả và dừng trò chơi |
| Google từ chối quyền hoặc phiên đăng nhập hết hạn | **Dừng đọc chat** → màn hình **Kết nối**: **Kết nối lại** kênh YouTube → **Chọn buổi live** và chọn lại đúng buổi → màn hình **Điều khiển**: **Bắt đầu đọc chat** |
| Không cho phép đọc chat | Bật chat của buổi live trong YouTube Studio |
| Phiên đang mở thuộc buổi live khác | Kết thúc phiên cũ trước, rồi bắt đầu lại |
| Đã đổi định dạng dữ liệu | Không tự khắc phục được. Ghi lại giờ và báo nhóm phát triển |

Nếu mất chat giữa vòng: bấm **Đóng nhận đáp án** (Ctrl+3) để chấm phần đã nhận, hoặc **Bỏ qua vòng** (Ctrl+4) để không ai bị thiệt.

## 4. OBS hoặc Overlay gặp sự cố

1. **Browser Source mất kết nối:** kiểm nguồn còn hiện trong scene, rồi làm mới nó trong OBS. Overlay tự lấy lại trạng thái vòng hiện tại.
2. **Đã thoát và mở lại Studio:** URL đã đổi. Ở màn hình **Kết nối**, bấm **Sao chép URL cho OBS** và dán lại.
3. **Nhạc nền kẹt ở mức nhỏ:** kết nối lại OBS trong Studio để trả mức nhạc cũ. Nếu không được, kéo tay trong mixer.
4. **OBS WebSocket mất:** Studio tự nối lại. Trò chơi vẫn chạy, chỉ không tự giảm nhạc.

## 5. Không có giọng đọc (Windows hoặc OpenAI)

**Ảnh hưởng:** Vòng không bị chặn. Lỗi giọng đọc chuyển sang âm thanh dự phòng.

1. Xem **Kiểm tra trước buổi live** trong menu khay: "có giọng đọc", "đang dùng âm thanh dự phòng" hay "chưa có nguồn âm thanh".
2. Âm thanh dự phòng: thường do máy chưa có giọng `vi-VN`. Có thể tiếp tục live; người dẫn đọc tên người thắng.
3. Không nghe gì trong OBS: kiểm **Control audio via OBS** và mixer của Browser Source.
4. Giọng đọc sai hoặc gây phiền: **Dừng giọng đọc khẩn cấp** (Ctrl+M). Bật lại không tự đọc tiếp các câu đã bỏ.

**OpenAI:** giọng OpenAI chưa được nối vào Studio (10.03), nên sự cố OpenAI hiện không ảnh hưởng buổi live. Khóa lưu trong Studio chưa được dùng để gọi dịch vụ. Cập nhật mục này khi 10.03 hoàn tất.

## 6. Studio tắt đột ngột

1. Mở lại Studio. Không xóa dữ liệu.
2. Panel **Điều khiển vòng** báo "Vòng bị gián đoạn sau khi khởi động lại" thì dùng **Bỏ qua vòng**. Điểm các vòng trước được giữ.
3. Dán lại URL Browser Source vào OBS và bắt đầu đọc chat lại.
4. Sau buổi live, bấm **Xuất gói hỗ trợ** ở màn hình **Cài đặt**, đọc lại tệp rồi gửi cho nhóm phát triển. Gói có tình trạng kết nối, các lần chuyển trạng thái và phần cuối nhật ký, không có bình luận hay tên người xem.
5. Studio không mở được thì lấy nhật ký theo vị trí trong hộp thoại lỗi. Khóa và token đã được che, nhưng hãy đọc lại trước khi gửi.

## Sau sự cố

Ghi lại: thời điểm bắt đầu và kết thúc, dấu hiệu, việc đã làm, `request_id`, gói hỗ trợ hoặc đoạn nhật ký liên quan. Lỗi trong code cần có regression test trước khi sửa.

## Tài liệu liên quan

- [Bản đồ xử lý sự cố](./TROUBLESHOOTING_MAP.md)
- [Sao lưu và khôi phục Cloud](./CLOUD_BACKUP.md)
- [Cloud deployment](../../infrastructure/plans/03-cloud-deployment.md)
- [Studio plan](../../apps/studio/PLAN.md)
