//! Phát timeline theo thời gian gốc nhân tốc độ, có pause/resume/seek (06.01).
//! Clock do caller inject (ms) nên test deterministic; không đọc đồng hồ ở đây.
use crate::timeline::TimedEvent;

/// Tốc độ tính theo phần nghìn: 1000 = thời gian gốc, 2000 = nhanh gấp đôi.
pub const MIN_SPEED_PERMILLE: u32 = 100;
pub const MAX_SPEED_PERMILLE: u32 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidSpeed;

#[derive(Debug)]
pub struct Player {
    events: Vec<TimedEvent>,
    next: usize,
    /// Vị trí trên timeline gốc, tính bằng micro-ms (×1000) để giữ chính xác khi đổi tốc độ.
    position: u64,
    speed_permille: u32,
    paused: bool,
    last_tick: Option<u64>,
}

impl Player {
    pub fn new(events: Vec<TimedEvent>, speed_permille: u32) -> Result<Self, InvalidSpeed> {
        check_speed(speed_permille)?;
        Ok(Self {
            events,
            next: 0,
            position: 0,
            speed_permille,
            paused: false,
            last_tick: None,
        })
    }

    pub fn position_ms(&self) -> u64 {
        self.position / 1000
    }
    pub fn is_paused(&self) -> bool {
        self.paused
    }
    pub fn is_finished(&self) -> bool {
        self.next >= self.events.len()
    }
    pub fn remaining(&self) -> usize {
        self.events.len().saturating_sub(self.next)
    }

    /// Tiến timeline tới `now_ms` (wall clock của caller) và trả các event đã tới hạn.
    pub fn advance(&mut self, now_ms: u64) -> Vec<TimedEvent> {
        self.tick(now_ms);
        let mut due = Vec::new();
        while let Some(event) = self.events.get(self.next) {
            if event.offset_ms.saturating_mul(1000) > self.position {
                break;
            }
            due.push(event.clone());
            self.next += 1;
        }
        due
    }

    /// Lấy toàn bộ event còn lại, bỏ qua thời gian (load test/burst).
    pub fn drain_all(&mut self) -> Vec<TimedEvent> {
        let rest = self.events.get(self.next..).unwrap_or_default().to_vec();
        self.next = self.events.len();
        rest
    }

    /// Thời gian wall clock (ms) tới event kế tiếp; `None` khi pause hoặc hết.
    pub fn wait_ms(&self) -> Option<u64> {
        if self.paused {
            return None;
        }
        let event = self.events.get(self.next)?;
        let gap = event
            .offset_ms
            .saturating_mul(1000)
            .saturating_sub(self.position);
        Some(gap / u64::from(self.speed_permille))
    }

    pub fn pause(&mut self, now_ms: u64) {
        self.tick(now_ms);
        self.paused = true;
    }

    pub fn resume(&mut self, now_ms: u64) {
        self.tick(now_ms);
        self.paused = false;
    }

    /// Nhảy tới offset; event trước vị trí mới bị bỏ qua, event từ vị trí đó được phát lại.
    pub fn seek(&mut self, now_ms: u64, offset_ms: u64) {
        self.tick(now_ms);
        self.position = offset_ms.saturating_mul(1000);
        self.next = self
            .events
            .partition_point(|event| event.offset_ms < offset_ms);
    }

    pub fn set_speed(&mut self, now_ms: u64, speed_permille: u32) -> Result<(), InvalidSpeed> {
        check_speed(speed_permille)?;
        self.tick(now_ms);
        self.speed_permille = speed_permille;
        Ok(())
    }

    fn tick(&mut self, now_ms: u64) {
        let elapsed = self.last_tick.map_or(0, |last| now_ms.saturating_sub(last));
        if !self.paused {
            self.position = self
                .position
                .saturating_add(elapsed.saturating_mul(u64::from(self.speed_permille)));
        }
        self.last_tick = Some(now_ms);
    }
}

fn check_speed(speed_permille: u32) -> Result<(), InvalidSpeed> {
    if (MIN_SPEED_PERMILLE..=MAX_SPEED_PERMILLE).contains(&speed_permille) {
        Ok(())
    } else {
        Err(InvalidSpeed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn events(offsets: &[u64]) -> Vec<TimedEvent> {
        offsets
            .iter()
            .map(|offset| TimedEvent {
                offset_ms: *offset,
                event: json!({"event_id": format!("e{offset}")}),
            })
            .collect()
    }
    fn ids(due: &[TimedEvent]) -> Vec<u64> {
        due.iter().map(|event| event.offset_ms).collect()
    }

    #[test]
    fn plays_at_original_and_custom_speed() -> Result<(), InvalidSpeed> {
        let mut player = Player::new(events(&[0, 1000, 2000, 4000]), 1000)?;
        assert_eq!(ids(&player.advance(10_000)), vec![0]);
        assert_eq!(player.wait_ms(), Some(1000));
        assert_eq!(ids(&player.advance(10_999)), Vec::<u64>::new());
        assert_eq!(ids(&player.advance(11_000)), vec![1000]);
        player.set_speed(11_000, 2000)?;
        assert_eq!(player.wait_ms(), Some(500));
        assert_eq!(ids(&player.advance(12_500)), vec![2000, 4000]);
        assert!(player.is_finished());
        assert_eq!(Player::new(Vec::new(), 99).err(), Some(InvalidSpeed));
        Ok(())
    }

    #[test]
    fn pause_freezes_timeline_and_seek_skips_or_replays() -> Result<(), InvalidSpeed> {
        let mut player = Player::new(events(&[0, 1000, 2000, 3000]), 1000)?;
        player.advance(0);
        player.pause(500);
        assert_eq!(player.wait_ms(), None);
        assert!(player.advance(5_000).is_empty());
        assert_eq!(player.position_ms(), 500);
        player.resume(5_000);
        assert_eq!(ids(&player.advance(5_500)), vec![1000]);
        player.seek(5_500, 3000);
        assert_eq!(player.remaining(), 1);
        assert_eq!(ids(&player.advance(5_500)), vec![3000]);
        player.seek(5_500, 1000);
        assert_eq!(ids(&player.advance(5_500)), vec![1000]);
        assert_eq!(player.remaining(), 2);
        Ok(())
    }
}
