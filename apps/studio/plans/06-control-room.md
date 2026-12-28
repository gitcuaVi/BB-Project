# 08.07 — Giao diện Studio

- [x] Điều khiển vòng nằm ngay màn hình đầu tiên, không phải cuộn để bấm.
- [x] Các panel chia thành bốn màn hình: Điều khiển, Bộ câu hỏi, Kết nối, Cài đặt.
- [x] Trạng thái bộ câu hỏi, YouTube, OBS và Browser Source thấy được ở mọi màn hình.
- [x] Thao tác chính, thao tác phụ và thao tác hủy có hình dạng và màu khác nhau.
- [x] Lỗi và thành công phân biệt được bằng cả màu, ký hiệu lẫn chữ.
- [x] Dùng được từ cửa sổ 460×360 tới toàn màn hình, bằng chuột và bàn phím.
- [x] Biểu tượng, khung cửa sổ, cửa sổ xem trước Overlay và trang báo kết quả đăng nhập Google có cùng nhận diện.

## Phạm vi

Chỉ đổi cách trình bày: trang trong `shell/`, khung cửa sổ, biểu tượng, nền của cửa sổ xem trước Overlay và trang hiện trong trình duyệt sau khi đăng nhập Google. Lệnh gọi xuống host và quy tắc cho phép thao tác giữ nguyên. CSP của trang không nới thêm gì.

## Kết quả (2026-12-25)

- **Bốn màn hình:** `views.js` mở màn hình chứa phần tử có ID trong địa chỉ. Liên kết, skip link và nút quay lại vì thế không cần biết panel nào nằm ở đâu.
- **Tình trạng:** `overview.js` chép lại dòng trạng thái của từng panel vào cạnh mọi màn hình. Panel vẫn là nơi duy nhất quyết định chữ và màu. Khi sự cố bắt đầu hoặc hết ở màn hình đang ẩn, dòng đó được đọc cho trình đọc màn hình.
- **Màu có nghĩa cố định** và cùng giá trị với Overlay (`theme.css`): xanh mint là đang nhận đáp án, xong hoặc tốt; vàng là đang chờ ai đó; san hô là sự cố hoặc thao tác không hoàn tác được. Script chỉ đặt `data-tone`; mỗi màu luôn đi kèm một ký hiệu (✓ … ! –).
- **Một nút sáng cho mỗi panel:** đó là bước panel đang chờ; làm xong thì nút trở lại màu thường. Nút chưa dùng được thì ẩn. Riêng bảy phím điều khiển vòng luôn giữ chỗ, để tay không bấm nhầm khi trạng thái đổi.
- **Câu trả lời cho phím bị từ chối** hiện ở chỗ tiêu đề của khung điều khiển. Ở đó nó luôn trong tầm nhìn mà không che và không đẩy phím nào, kể cả phím dừng giọng khẩn cấp. Bấm phím tắt từ màn hình khác thì màn hình Điều khiển mở ra cùng câu đó. "Chưa thể dùng…" tự mất khi phím sáng lên; các câu khác mất khi vòng hoặc phiên đó qua đi.
- **Bố cục theo chỗ còn lại:**
    - Rộng từ 864 px và cao từ 592 px: thương hiệu, màn hình và tình trạng thành cột bên trái. Cửa sổ cao tới 736 px thì cột tự nén để không có thanh cuộn riêng.
    - Rộng nhưng thấp, ví dụ một dải đặt dưới OBS: ba phần đó gộp thành thanh ngang phía trên.
    - Nhỏ hơn: thanh ngang dính ở mép trên, phần thương hiệu cuộn đi.
    - Cửa sổ lớn: cỡ chữ tăng theo cửa sổ, tối đa 150%.
- **Bảng xếp hạng:** họ tên đầy đủ thông thường hiện trọn bên cạnh điểm năm chữ số. Cột hẹp thì tên chiếm cả hàng trên. Tên rỗng hoặc toàn ký tự không thấy được ghi "Người xem", giống Overlay.
- **Chủ đề tương phản của Windows** (`contrast.css`): khi Windows thay hết màu, khung panel, phím đang sáng, màn hình đang mở và bước của vòng vẫn phân biệt được.
- **Font:** Segoe UI của Windows cho mọi chữ. [ADR 0061](../../../docs/decisions/0061-studio-flat-look.md)
- **Cửa sổ:** 1080×680, nhỏ nhất 460×360, khung tối. Màu nền cửa sổ trùng màu nền trang nên không chớp trắng khi mở.
- **Xem trước Overlay:** nền xanh xám thay cho nền trắng. Overlay trong suốt, nên cửa sổ này cần một màu đóng vai hình video.
- **Trang sau khi đăng nhập Google** (`runtime/src/youtube_connection/answer_page.rs`): ba trang tĩnh "Đã đăng nhập Google", "Chưa cấp quyền", "Yêu cầu không hợp lệ". CSP chỉ cho đúng khối style của trang bằng hash SHA-256 và không cho tải gì thêm.
- **Biểu tượng:** `icons/icon.svg` là bản gốc, cùng hình với logo trong trang. `icon.ico` có tám khung, mỗi khung vẽ thẳng từ SVG ở đúng cỡ: 32, 16, 20, 24, 40, 48, 64 (BMP 32 bit) và 256 (PNG). Đừng thu nhỏ từ một ảnh lớn: Windows lấy khung 20, 24, 40 hoặc 48 ở tỉ lệ màn hình 125% và 150%, khung thiếu sẽ bị răng cưa.

### Làm phẳng giao diện (2026-12-28)

- **Thẻ phẳng, viền mảnh** thay cho khối nổi. Pha của vòng hiện ở mép trên của khung điều khiển và ở thanh năm bước.
- **Ba nhóm phím:** ba bước của vòng to nhất; **Bỏ qua vòng** đứng riêng, có vạch ngăn với nhóm giọng đọc. Thứ tự Ctrl+1…6 và Ctrl+M không đổi.
- **Cột Tình trạng** ghi một dòng cho mỗi mục, rê chuột thấy đủ câu. Mục có sự cố có nền san hô và được hai dòng.
- **Hộp xác nhận** nằm trong trang, cùng tông với cửa sổ. Focus ở nút **Quay lại**; phím tắt không chạy khi câu hỏi đang mở. [08.03e](./03e-destructive-confirmation.md)

### Kiểm chứng

- Đo lại ngày 2026-12-28: mọi chữ có tương phản từ 5,4:1 trên điểm ảnh nền thật, trừ ba số mờ trang trí khi bảng xếp hạng còn trống.

- [layout.browser.test.mjs](../tests/layout.browser.test.mjs) mở trang thật bằng Chromium với đúng CSP của ứng dụng. Màn hình Điều khiển được đo ở 14 cỡ cửa sổ và 5 tình huống, ba màn hình còn lại ở 4 cỡ và 2 tình huống. Test báo lỗi khi:
    - một phím điều khiển vòng nằm ngoài tầm bấm;
    - câu trả lời dài nhất cho phím bị từ chối không hiện trọn, che phím hoặc đẩy phím;
    - liên kết mở màn hình mà không thấy tiêu đề;
    - phần tử đang có focus nằm dưới thanh trên (lỗi này đã có thật khi đi ngược bằng Shift+Tab);
    - câu hỏi xác nhận không hiện trọn, hoặc focus không ở nút an toàn;
    - chữ hoặc gợi ý trong ô nhập bị cắt, trang hoặc cột trái phải cuộn thêm;
    - họ tên thông thường trong bảng xếp hạng bị rút gọn;
    - dòng trạng thái đang trống bị gỡ khỏi trang, vì trình đọc màn hình sẽ bỏ lỡ câu đầu tiên của nó.
- [shell-page.test.mjs](../tests/shell-page.test.mjs) kiểm phần tĩnh: màu trùng với Overlay, mọi biến CSS đều có định nghĩa, khung cửa sổ, các khung trong `icon.ico`, và logo ở ba nơi cùng một hình.
- Mỗi script có test riêng cho chữ, `data-tone`, nút sáng và nút ẩn.
- Đo bằng tay ngày 2026-12-25: mọi chữ có tương phản từ 5,4:1 trên điểm ảnh nền thật, kể cả phím đang khóa. Đi hết bốn màn hình bằng Tab và Shift+Tab đều thấy phần tử đang chọn.
- Chủ đề tương phản tối và sáng đã xem bằng chế độ giả lập của Chromium, chưa bật trên Windows.
- Đã chạy trên cửa sổ Studio thật trong hồ sơ Simulator (Windows 10, WebView2 159), gồm cửa sổ xem trước Overlay. Trang đăng nhập đã mở trong Chrome bằng đúng các byte mà listener trả về.

## Chưa làm

- Chưa thử với trình đọc màn hình.
- Chưa đi hết luồng đăng nhập với Google thật; xem [09.01b](../../../crates/connector-youtube/plans/01b-studio-oauth-flow.md).

## Tài liệu liên quan

- [Studio plan](../PLAN.md)
- [08.03 — Live control](./03-live-control.md)
- [07.06 — Giao diện Overlay](../../overlay/plans/06-visual-design.md)
- [Shared packages plan](../../../packages/PLAN.md)
