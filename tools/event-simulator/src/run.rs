//! Vòng phát: lấy event tới hạn từ Player, gửi tuần tự, nhận lệnh điều khiển (pause/resume/seek).
use crate::player::Player;
use crate::sink::{HttpSink, SinkError};
use crate::summary::Summary;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Lệnh điều khiển trong lúc phát (CLI đọc từ stdin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Pause,
    Resume,
    Seek(u64),
    Speed(u32),
    Stop,
}

/// Parse một dòng lệnh: `p`, `r`, `s <ms>`, `x <permille>`, `q`.
pub fn parse_control(line: &str) -> Option<Control> {
    let mut parts = line.split_whitespace();
    let control = match parts.next()? {
        "p" => Control::Pause,
        "r" => Control::Resume,
        "q" => Control::Stop,
        "s" => Control::Seek(parts.next()?.parse().ok()?),
        "x" => Control::Speed(parts.next()?.parse().ok()?),
        _ => return None,
    };
    parts.next().is_none().then_some(control)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pacing {
    /// Theo timeline nhân tốc độ của Player.
    Timeline,
    /// Gửi liên tiếp, bỏ qua thời gian (load test/burst).
    AsFastAsPossible,
}

/// Phát tới khi hết timeline hoặc nhận `Stop`. Lỗi cấu hình (401/403/kết nối) dừng ngay.
pub async fn play(
    mut player: Player,
    sink: &HttpSink,
    pacing: Pacing,
    mut controls: mpsc::Receiver<Control>,
) -> Result<Summary, SinkError> {
    let started = Instant::now();
    let now = || u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut summary = Summary::default();
    loop {
        let due = match pacing {
            Pacing::AsFastAsPossible => player.drain_all(),
            Pacing::Timeline => player.advance(now()),
        };
        for timed in due {
            let outcome = sink.send(&timed.event).await?;
            summary.record(&outcome.status, outcome.code.as_deref());
        }
        if player.is_finished() || pacing == Pacing::AsFastAsPossible {
            return Ok(summary);
        }
        let wait = player
            .wait_ms()
            .map_or(Duration::from_millis(200), Duration::from_millis);
        tokio::select! {
            control = controls.recv() => match control {
                Some(Control::Pause) => player.pause(now()),
                Some(Control::Resume) => player.resume(now()),
                Some(Control::Seek(offset)) => player.seek(now(), offset),
                Some(Control::Speed(speed)) => {
                    // Tốc độ ngoài giới hạn bị bỏ qua, giữ tốc độ hiện tại.
                    let _ = player.set_speed(now(), speed);
                }
                Some(Control::Stop) => return Ok(summary),
                // Không còn nguồn điều khiển (stdin đóng): tiếp tục phát.
                None => tokio::time::sleep(wait).await,
            },
            _ = tokio::time::sleep(wait) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_lines_parse_strictly() {
        assert_eq!(parse_control("p"), Some(Control::Pause));
        assert_eq!(parse_control(" r "), Some(Control::Resume));
        assert_eq!(parse_control("s 2500"), Some(Control::Seek(2500)));
        assert_eq!(parse_control("x 2000"), Some(Control::Speed(2000)));
        assert_eq!(parse_control("q"), Some(Control::Stop));
        for bad in ["", "s", "s -1", "s 1 2", "pause", "x fast"] {
            assert_eq!(parse_control(bad), None, "{bad}");
        }
    }
}
