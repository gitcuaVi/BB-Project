//! Vòng chạy một buổi live chat YouTube (09.03): đọc từng trang, giao cho `EventSink`, commit
//! cursor, chờ đúng nhịp của YouTube và reconnect có backoff khi lỗi tạm thời.
//!
//! Không ngủ, không đọc đồng hồ và không random: `RunnerEnv` cấp việc chờ và mẫu jitter, nên test
//! chạy tức thì và xác định. Cursor chỉ được commit sau khi sink xác nhận đã nhận bền vững lô
//! (at-least-once; Engine dedup theo `(platform, event_id)`).

use crate::{ChatTransport, YouTubeConnector};
use live_quiz_connector_core::{
    BackoffPolicy, ConnectorError, ConnectorErrorCode, ConnectorHealth, CursorCheckpoint,
    InboundBatch, LiveReference, PlatformConnector, ReconnectDecision, ReconnectSupervisor,
    ResumeCursor,
};
use std::future::Future;

/// Nhịp gọi khi YouTube không nói gì.
pub const DEFAULT_POLL_MS: u64 = 5_000;
/// Không gọi nhanh hơn mức này dù YouTube cho phép: mỗi lần gọi tốn 5 đơn vị quota, và nhịp 1
/// giây dùng hết hạn mức mặc định 10.000 đơn vị mỗi ngày sau khoảng 33 phút (ADR 0056).
pub const MIN_POLL_MS: u64 = 3_000;
/// Chờ trước khi đọc lại một trang mà Engine chưa nhận kịp.
pub const SINK_BUSY_RETRY_MS: u64 = 2_000;
/// Không chờ lâu hơn mức này dù YouTube yêu cầu, để chat không đứng hình.
pub const MAX_POLL_MS: u64 = 60_000;
/// Hết quota ngày chỉ hồi lúc nửa đêm giờ Thái Bình Dương; thử lại thưa thay vì dồn dập.
pub const QUOTA_RETRY_MS: u64 = 15 * 60 * 1000;
/// Đơn vị quota một lần gọi `liveChatMessages.list` (ADR 0056).
pub const LIST_CALL_QUOTA_UNITS: u64 = 5;
/// Hạn mức mặc định mỗi ngày của một dự án Google Cloud mới. Dự án có thể được cấp nhiều hơn.
pub const DEFAULT_DAILY_QUOTA_UNITS: u64 = 10_000;

/// Môi trường của vòng chạy: chờ và nguồn jitter.
pub trait RunnerEnv: Send {
    /// Chờ `delay_ms`. Trả `false` khi phải dừng (người dùng hủy, Studio thoát).
    fn wait(&mut self, delay_ms: u64) -> impl Future<Output = bool> + Send;

    fn jitter_sample(&mut self) -> u64;
}

/// Sink không nhận được lô.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinkError {
    /// Engine tạm thời quá tải. Vòng chạy không commit cursor, chờ rồi đọc lại đúng trang đó;
    /// Engine dedup những event đã nhận.
    Busy,
    /// Engine không còn nhận được event của nguồn này (phiên đã đóng, gắn với nguồn khác, hoặc
    /// worker đã dừng). Đọc tiếp chỉ vứt event, nên vòng chạy dừng.
    Closed,
}

/// Nơi nhận kết quả của vòng chạy.
pub trait EventSink: Send {
    /// Giao một lô cho Engine. `Ok` nghĩa là đã nhận bền vững.
    fn deliver(
        &mut self,
        batch: &InboundBatch,
    ) -> impl Future<Output = Result<(), SinkError>> + Send;

    /// Cursor mới nhất đã commit; người gọi lưu lại để resume sau khi khởi động lại.
    fn commit_cursor(&mut self, cursor: &ResumeCursor);

    /// Chỉ gọi khi health hoặc mã lỗi thay đổi.
    fn health_changed(&mut self, health: ConnectorHealth, error: Option<ConnectorErrorCode>);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// Buổi live đã kết thúc; mọi event đã được giao.
    LiveEnded,
    Cancelled,
    /// Lỗi không tự khỏi: cần kết nối lại, đổi quyền hoặc cập nhật connector.
    Failed(ConnectorErrorCode),
    /// Engine không còn nhận event của nguồn này (`SinkError::Closed`).
    SinkFailed,
}

/// Chạy tới khi live kết thúc, bị hủy hoặc gặp lỗi không tự khỏi.
pub async fn run_live_chat<T: ChatTransport>(
    connector: &mut YouTubeConnector<T>,
    live: &LiveReference,
    resume_from: Option<ResumeCursor>,
    policy: BackoffPolicy,
    env: &mut impl RunnerEnv,
    sink: &mut impl EventSink,
) -> StopReason {
    let mut checkpoint = CursorCheckpoint::restored(resume_from);
    let mut supervisor = ReconnectSupervisor::new(policy);
    let mut reported: Option<(ConnectorHealth, Option<ConnectorErrorCode>)> = None;
    let mut needs_connect = true;
    loop {
        let attempt = if needs_connect {
            connector
                .connect(live, checkpoint.resume_point())
                .await
                .map(|()| None)
        } else {
            connector.next_batch().await.map(Some)
        };
        let batch = match attempt {
            Ok(Some(batch)) => batch,
            Ok(None) => {
                needs_connect = false;
                continue;
            }
            Err(error) => {
                needs_connect = true;
                if let Some(stop) = recover(error, &mut supervisor, env, sink, &mut reported).await
                {
                    return stop;
                }
                continue;
            }
        };
        supervisor.on_connected();
        checkpoint.stage(batch.cursor.clone());
        if !batch.events.is_empty() {
            match sink.deliver(&batch).await {
                Ok(()) => {}
                Err(SinkError::Closed) => {
                    checkpoint.discard_staged();
                    return StopReason::SinkFailed;
                }
                Err(SinkError::Busy) => {
                    // Đọc lại trang này từ cursor đã commit sau khi Engine đã rảnh.
                    checkpoint.discard_staged();
                    needs_connect = true;
                    if !env.wait(SINK_BUSY_RETRY_MS).await {
                        return StopReason::Cancelled;
                    }
                    continue;
                }
            }
        }
        if let Some(cursor) = checkpoint.commit() {
            sink.commit_cursor(cursor);
        }
        let health = connector.health();
        report(sink, &mut reported, health, None);
        if health == ConnectorHealth::Disconnected {
            return StopReason::LiveEnded;
        }
        let delay = poll_delay_ms(connector.diagnostics().suggested_poll_interval_ms);
        if !env.wait(delay).await {
            return StopReason::Cancelled;
        }
    }
}

/// Nhịp gọi tiếp theo theo lời YouTube, kẹp trong `[MIN_POLL_MS, MAX_POLL_MS]`.
pub fn poll_delay_ms(suggested: Option<u64>) -> u64 {
    suggested
        .unwrap_or(DEFAULT_POLL_MS)
        .clamp(MIN_POLL_MS, MAX_POLL_MS)
}

/// `None` nghĩa là đã chờ xong và nên thử lại; `Some` là lý do dừng.
async fn recover(
    error: ConnectorError,
    supervisor: &mut ReconnectSupervisor,
    env: &mut impl RunnerEnv,
    sink: &mut impl EventSink,
    reported: &mut Option<(ConnectorHealth, Option<ConnectorErrorCode>)>,
) -> Option<StopReason> {
    let error = with_quota_window(error);
    report(
        sink,
        reported,
        error.code.health_on_failure(),
        Some(error.code),
    );
    match supervisor.on_failure(&error, env.jitter_sample()) {
        ReconnectDecision::Stop { .. } => Some(match error.code {
            ConnectorErrorCode::LiveEnded | ConnectorErrorCode::LiveNotFound => {
                StopReason::LiveEnded
            }
            code => StopReason::Failed(code),
        }),
        ReconnectDecision::RetryAfter { delay_ms, .. } => {
            (!env.wait(delay_ms).await).then_some(StopReason::Cancelled)
        }
    }
}

fn with_quota_window(error: ConnectorError) -> ConnectorError {
    if error.code == ConnectorErrorCode::QuotaExceeded && error.retry_after_ms.is_none() {
        error.with_retry_after(QUOTA_RETRY_MS)
    } else {
        error
    }
}

fn report(
    sink: &mut impl EventSink,
    reported: &mut Option<(ConnectorHealth, Option<ConnectorErrorCode>)>,
    health: ConnectorHealth,
    error: Option<ConnectorErrorCode>,
) {
    if *reported != Some((health, error)) {
        *reported = Some((health, error));
        sink.health_changed(health, error);
    }
}
