# 15.03a — Soak OBS Browser Source

- [x] Harness giữ cùng OBS portable, Browser Source và Local API trong suốt lượt chạy.
- [x] Theo chu kỳ chạy một phiên mới, kiểm khung hình và tín hiệu audio trên mixer, xác nhận ACK trong SQLite.
- [x] Ghi tiến độ, RAM của tiến trình OBS và số khung hình OBS bỏ qua. Lượt cuối bắt đầu sau thời lượng yêu cầu.
- [x] Nghiệm thu với lượt chạy đủ bốn giờ.
- [x] Ghi bộ nhớ riêng của `obs64.exe` và các tiến trình `obs-browser-page.exe` ở mỗi lần kiểm.
- [x] Tắt OBS và xóa bản sao tạm sau mỗi lượt, kể cả khi test thất bại.
- [x] Đo tải GPU và VRAM liên tục giữa hai lần kiểm, tách phần của OBS và chương trình khác dùng nhiều nhất.

Build Overlay production trước khi chạy. Trên Windows desktop, lệnh mặc định chạy tối thiểu 14.400 giây với một lần kiểm mỗi 60 giây.

```powershell
$env:LQS_TEST_OBS_ROOT = 'C:/Program Files/obs-studio'
cargo test -p live-quiz-local-api --test obs_voice obs_browser_source_soak --locked -- --ignored --nocapture
```

Đặt `LQS_TEST_OBS_SOAK_SECONDS` và `LQS_TEST_OBS_SOAK_INTERVAL_SECONDS` để chạy kiểm tra ngắn. Mỗi dòng `OBS soak probe=` xác nhận một phiên đã hoàn tất. Kết quả bốn giờ cần dòng `OBS soak complete` ghi ít nhất 14.400 giây và kết quả test đạt. Thống kê RAM, GPU và khung hình là dữ liệu quan sát, tách khỏi điều kiện kiểm hình, mixer và ACK.

Các số RAM trên mỗi dòng, tính bằng MB:

| Trường | Ý nghĩa |
|---|---|
| `obs_memory_mb` | Working set của `obs64.exe` do OBS báo. Số này tụt khi Windows thu hồi RAM. |
| `obs_private_mb` | Bộ nhớ riêng (private bytes) của `obs64.exe`. |
| `browser_private_mb` | Tổng bộ nhớ riêng của các tiến trình `obs-browser-page.exe`. |
| `browser_renderer_mb` | Phần của các renderer, gồm trang Overlay. |
| `browser_gpu_mb` | Phần của tiến trình GPU. |
| `browser_processes` | Số tiến trình `obs-browser-page.exe`. |

Để tìm rò rỉ, theo dõi các số bộ nhớ riêng. Test chỉ đo OBS do chính nó mở và báo lỗi nếu không đọc được số nào.

Tải GPU được lấy mẫu mỗi giây từ bộ đếm của Windows. Mỗi dòng tóm tắt các mẫu kể từ lần kiểm trước. "Tải" là phần trăm thời gian bận của engine bận nhất trong từng mẫu, giống cách Task Manager hiển thị.

| Trường | Ý nghĩa |
|---|---|
| `gpu_avg_percent` | Tải trung bình của mọi chương trình cộng lại. |
| `gpu_avg_obs_percent` | Phần trung bình của `obs64.exe` và các tiến trình `obs-browser-page.exe` của nó. |
| `gpu_peak_percent` | Mẫu cao nhất. |
| `gpu_peak_obs_percent` | Phần của OBS trong mẫu cao nhất. |
| `gpu_peak_other`, `gpu_peak_other_percent` | Chương trình ngoài OBS dùng nhiều nhất trong mẫu cao nhất, và phần của nó. |
| `gpu_memory_mb` | VRAM đang dùng của cả card, mức cao nhất. |

Khi `render_skipped_frames` tăng, xem các số `gpu_peak_*` cùng dòng: `gpu_peak_percent` gần 100 mà phần của OBS nhỏ nghĩa là chương trình khác đang chiếm GPU. Một mẫu đọc lỗi chỉ được in ra rồi đo tiếp; test chỉ báo lỗi khi từ lần kiểm trước không có mẫu nào và chờ thêm 20 giây vẫn không có. Log có tên chương trình đang chạy trên máy, nên xem lại trước khi gửi cho người khác. Trong lượt 40 giây chạy song song hai bản, phần đo GPU tốn thêm khoảng 0,3% CPU của máy 24 luồng và không làm đổi RAM của OBS.

Khi xong, kể cả lúc thất bại, test tắt OBS cùng các tiến trình `obs-browser-page.exe` của nó rồi xóa bản sao OBS trong `%TEMP%\lqs-obs-*`. Renderer có thể sống thêm khoảng 5 giây sau khi OBS bị tắt và khóa các file đó, nên phải tắt riêng. Nếu vẫn không xóa được, test báo lỗi kèm đường dẫn.

Dừng giữa chừng bằng Ctrl+C thì OBS tắt theo, nhưng test không kịp dọn. Khi đó tự xóa các thư mục `%TEMP%\lqs-obs-*`, mỗi thư mục khoảng 460 MB.

Lượt 4 giờ đầu tiên ngày 2026-11-26 đạt 21 lần kiểm và dừng ở phút 21 vì thiếu tín hiệu mixer hoặc ACK. Harness hiện đọc SQLite theo chu kỳ độc lập với WebSocket, in riêng trạng thái SQLite và việc nhận peak khi hết hạn, đồng thời giữ bản sao bundle production trong thư mục tạm của lượt chạy. Smoke test và lượt tăng tốc đạt 180 phiên trong 181 giây, tổng số khung hình OBS bỏ qua bằng 0.

Lượt nghiệm thu từ tối 26/11 đến sáng 27/11/2026 (UTC+7) đạt 14.400 giây với OBS Studio 31.1.2 và Browser Source 1080×1920. Cả 241 lần kiểm hình, mixer và ACK đều đạt. OBS ghi nhận tổng cộng 5 khung hình bỏ qua và dùng 94,32 MB RAM ở lần kiểm cuối. Log kết thúc bằng `OBS soak complete elapsed_s=14400 probes=241` và `test result: ok`.

Lượt 4 giờ ngày 22/12/2026 cũng đạt 241/241 lần kiểm với 5 khung hình bỏ qua. `obs_memory_mb` tụt từ 100 xuống 28 ở phút 196, trùng lúc máy đang build nặng; nguyên nhân chưa xác minh. Vì vậy harness đo thêm bộ nhớ riêng.

Lượt tăng tốc 20 phút cùng ngày chạy 1.190 phiên liên tiếp, bỏ qua 3 khung hình. Bộ nhớ riêng gần như đi ngang:

| Tiến trình | Phút 1–3 | Hai phút cuối |
|---|---|---|
| Trang Overlay (renderer) | 37,0 MB | 38,0 MB |
| GPU | 79,0 MB | 79,8 MB |
| Tất cả `obs-browser-page.exe` | 149,1 MB | 151,8 MB |
| `obs64.exe` | 122,0 MB | 121,8 MB |

Số của lượt này do script ngoài lấy mỗi 5 giây, trước khi harness có phần đo. Một lượt 45 giây sau đó cho thấy hai cách đo lệch nhau không quá 0,2 MB.

Lượt 4 giờ ngày 23/12/2026 là lượt đầu tiên dùng phần đo mới, với OBS Studio 31.1.2 và Browser Source 1080×1920. Cả 241 lần kiểm đều đạt và không để lại thư mục tạm nào. Bộ nhớ riêng tăng trong khoảng hai giờ đầu rồi đi ngang (trung bình theo giờ, MB):

| Tiến trình | Giờ 1 | Giờ 2 | Giờ 3 | Giờ 4 |
|---|---|---|---|---|
| Trang Overlay (renderer) | 42,0 | 45,0 | 46,3 | 46,4 |
| GPU | 68,7 | 69,5 | 71,2 | 71,3 |
| Tất cả `obs-browser-page.exe` | 132,6 | 136,5 | 140,3 | 140,7 |
| `obs64.exe` | 122,6 | 123,8 | 123,8 | 123,8 |

OBS bỏ qua 492 khung hình, so với 5 ở hai lượt trước. Toàn bộ rơi vào 22 phút đầu, gần như tất cả từ phút 13 đến 22; từ đó đến hết lượt không tăng thêm. Máy đang được dùng cho việc khác trong lúc chạy. Nguyên nhân chưa xác minh: tải CPU đo mỗi phút chỉ khớp với lần tăng cuối (100% ở phút 21), còn tải GPU khi đó chưa được ghi. Harness đo GPU từ sau lượt này.

Lượt 4 giờ từ tối 23/12 đến rạng sáng 24/12/2026 là lượt đầu tiên có đo GPU, cùng phiên bản OBS và kích thước Browser Source, trên card Quadro K600. Cả 241 lần kiểm đều đạt, OBS không bỏ qua khung hình nào và không để lại thư mục tạm. Trung bình theo giờ:

| Số đo | Giờ 1 | Giờ 2 | Giờ 3 | Giờ 4 |
|---|---|---|---|---|
| Trang Overlay (renderer), MB | 42,4 | 46,0 | 46,1 | 46,1 |
| Tất cả `obs-browser-page.exe`, MB | 141,1 | 137,2 | 139,9 | 140,4 |
| `obs64.exe`, MB | 120,7 | 121,6 | 121,2 | 121,2 |
| Tải GPU của mọi chương trình, % | 20,8 | 20,9 | 25,9 | 18,4 |
| Tải GPU của OBS, % | 4,5 | 5,6 | 7,4 | 9,1 |
| VRAM của cả card, MB | 807 | 881 | 872 | 896 |

Bộ nhớ riêng đi ngang từ giờ thứ hai. Tải GPU của OBS tăng theo giờ nhưng không phải tăng dần: số này nhảy qua lại giữa mức khoảng 4–5% và khoảng 9%, tải của chương trình khác thường đổi cùng lúc, và 80 phút cuối đứng ở khoảng 9%. Có thể do card đổi xung nhịp; harness không đo xung nhịp nên chưa xác minh.

Mẫu GPU cao nhất là 72,4%, trong đó 60,4 điểm thuộc một chương trình khác và 3,2 điểm thuộc OBS; lúc đó không mất khung hình. VRAM cao nhất là 954 MB. Lượt này không lặp lại hiện tượng bỏ qua 492 khung hình, nên nguyên nhân vẫn chưa xác minh.

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Smoke test OBS](./03-obs-browser-source.md)
