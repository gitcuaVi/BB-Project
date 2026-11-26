# Voice mute control v1

## Ownership và transport

`GET /control/voice-mute` trả VoiceMuteState; `POST /control/voice-mute` nhận VoiceMuteCommand và trả VoiceMuteResult. Chỉ bearer role control, cùng Host/Origin guard của Local API, không nhận credential qua query. POST application/json, tối đa 4096 byte. Response JSON có Cache-Control: no-store.

Mute là setting của runtime worker, áp cho mọi game session trong lần chạy đó. Không phải game command và không thay scoring/result. Không thêm field hoặc enum vào game-state v1 đã phát hành; Overlay nhận terminal voice status theo protocol đang có.

## Revision và retry

- Client đọc state để lấy runtime_id/revision, rồi gửi command_id mới, cùng runtime_id, expected_revision và boolean is_muted. Đây là absolute set, không phải toggle.
- Server reject runtime ID sai; trong đúng runtime, receipt accepted đã nhớ được kiểm trước revision. Cùng ID/cùng nội dung → duplicate với state của receipt gốc; khác nội dung → command_id_conflict.
- Revision khác current → revision_mismatch. Mỗi command accepted tăng revision, kể cả boolean không đổi. Revision là safe integer không âm, không wrap; hết miền → revision_exhausted.
- Cache giữ tối đa 256 accepted receipt; rejected không giữ ID. Sau eviction, expected_revision cũ vẫn ngăn apply lại. Không có cam kết durable receipt qua restart.
- HTTP 200 cho accepted/duplicate/rejected. Rejected luôn chứa current state và error_code, accepted/duplicate chứa original receipt state và không có error_code. UI chỉ apply response cùng runtime ID và không ghi đè state mới bằng revision cũ; khi cần lấy GET lại.
- HTTP 400 cho JSON sai/vi phạm schema/major không hỗ trợ; 401/403 cho auth/role, 413/415 cho size/MIME. Worker bận/dừng/timeout → 503; retry cùng command không đổi ID/nội dung vì command có thể đã được xử lý.

## Mute, unmute và recovery

- Mute dừng toàn bộ voice job đang mở trong queue và bỏ artifact; kết quả provider/ACK đến muộn không hồi sinh job. Request synthesis đã queued nhưng chưa chạy bị bỏ. Provider đang chạy có thể hoàn tất trong budget riêng; audio đó không được phát.
- Worker không tạo/phát job mới khi mute; vòng tới announcing được Engine kết thúc bằng cancelled, giữ nguyên RoundResult/leaderboard. Engine vẫn là owner transition. Nếu store lỗi, queue vẫn dừng, worker ghi lỗi và thử callback kết thúc lại khi poll.
- WebSocket phát status terminal để Overlay dừng fetch/playback và bỏ job khỏi queue. Snapshot/reconnect không tự phát voice cũ. Không cần consumer hiểu một field mute mới.
- Unmute chỉ cho phép job tương lai; không phục hồi artifact hoặc job đã cancelled. Phát lại cần explicit replay ID mới. Replay mới khi đang mute trả voice_unavailable qua GameCommandResult hiện có.
- Restart sinh runtime ID mới, revision 0 và is_muted false. Đây là setting volatile; Studio cần đọc state mới trước thao tác. Game recovery không tự resume audio, kể cả khi setting reset. Settings bền vững trong desktop không thuộc contract này.

## Tài liệu liên quan

- [Schema command](../json-schema/voice-mute-command.v1.schema.json)
- [Schema state](../json-schema/voice-mute-state.v1.schema.json)
- [Schema result](../json-schema/voice-mute-result.v1.schema.json)
- [OpenAPI](../openapi/local-voice-mute.v1.openapi.json)
- [Plan](../plans/06-emergency-voice-mute.md)
