//! 11.03 — Giảm nhạc nền khi voice phát và khôi phục idempotent, kể cả sau crash.
//!
//! Journal ghi âm lượng gốc trước khi đổi bất cứ thứ gì. Nếu Studio chết giữa chừng, lần mở
//! sau đọc journal và `restore` đưa nhạc về mức gốc; nhạc không bị giảm vĩnh viễn.
use crate::client::{MAX_VOLUME_DB, MIN_VOLUME_DB, ObsClient};
use crate::error::ObsError;
use serde_json::{Value, json};
use std::future::Future;
use std::path::PathBuf;
use tokio::sync::Mutex;

/// Phần của OBS mà ducking cần; tách ra để test không cần OBS thật.
pub trait AudioMixer: Send + Sync {
    fn volume_db(&self, input: &str) -> impl Future<Output = Result<f64, ObsError>> + Send;
    fn set_volume_db(
        &self,
        input: &str,
        db: f64,
    ) -> impl Future<Output = Result<(), ObsError>> + Send;
}

impl AudioMixer for ObsClient {
    async fn volume_db(&self, input: &str) -> Result<f64, ObsError> {
        self.input_volume_db(input).await
    }

    async fn set_volume_db(&self, input: &str, db: f64) -> Result<(), ObsError> {
        self.set_input_volume_db(input, db).await
    }
}

#[derive(Debug)]
pub enum DuckError {
    Obs(ObsError),
    /// Không ghi hoặc đọc được journal; không đổi âm lượng khi chưa ghi được journal.
    Journal,
    /// Mức giảm nằm ngoài dải OBS.
    InvalidLevel,
}

impl std::fmt::Display for DuckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Obs(error) => error.fmt(f),
            Self::Journal => f.write_str("obs_duck_journal"),
            Self::InvalidLevel => f.write_str("obs_duck_invalid_level"),
        }
    }
}

impl std::error::Error for DuckError {}

impl From<ObsError> for DuckError {
    fn from(error: ObsError) -> Self {
        Self::Obs(error)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Ducked {
    input: String,
    original_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuckOutcome {
    Ducked,
    /// Đã giảm sẵn (gọi lại, hoặc journal cũ còn từ lần chạy trước).
    AlreadyDucked,
    /// Nhạc vốn đã nhỏ hơn mức đích nên không đổi.
    NotNeeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreOutcome {
    Restored,
    NothingToRestore,
}

pub struct Ducker<M> {
    mixer: M,
    journal: PathBuf,
    active: Mutex<Option<Ducked>>,
}

impl<M> std::fmt::Debug for Ducker<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ducker").finish_non_exhaustive()
    }
}

impl<M: AudioMixer> Ducker<M> {
    /// Mở journal. Journal còn lại nghĩa là lần trước chưa khôi phục: gọi [`Self::restore`] sớm.
    pub fn open(mixer: M, journal: PathBuf) -> Result<Self, DuckError> {
        let active = read_journal(&journal)?;
        Ok(Self {
            mixer,
            journal,
            active: Mutex::new(active),
        })
    }

    pub async fn has_pending_restore(&self) -> bool {
        self.active.lock().await.is_some()
    }

    /// Giảm `input` xuống `target_db`. Gọi lặp lại không ghi đè âm lượng gốc bằng mức đã giảm.
    pub async fn duck(&self, input: &str, target_db: f64) -> Result<DuckOutcome, DuckError> {
        if !target_db.is_finite() || !(MIN_VOLUME_DB..=MAX_VOLUME_DB).contains(&target_db) {
            return Err(DuckError::InvalidLevel);
        }
        let mut active = self.active.lock().await;
        if let Some(current) = active.as_ref() {
            if current.input == input {
                // Giữ nguyên mức gốc đã lưu; chỉ bảo đảm nhạc đang ở mức giảm.
                self.mixer.set_volume_db(input, target_db).await?;
                return Ok(DuckOutcome::AlreadyDucked);
            }
            // Journal của nguồn khác: khôi phục trước để không mất mức gốc của nó.
            let stale = current.clone();
            self.mixer
                .set_volume_db(&stale.input, stale.original_db)
                .await?;
            remove_journal(&self.journal)?;
            *active = None;
        }
        let original_db = self.mixer.volume_db(input).await?;
        if original_db <= target_db {
            return Ok(DuckOutcome::NotNeeded);
        }
        let ducked = Ducked {
            input: input.to_owned(),
            original_db,
        };
        // Journal trước, đổi âm lượng sau: crash ở giữa vẫn khôi phục được.
        write_journal(&self.journal, &ducked)?;
        *active = Some(ducked);
        self.mixer.set_volume_db(input, target_db).await?;
        Ok(DuckOutcome::Ducked)
    }

    /// Đưa nhạc về mức gốc rồi xóa journal. Lỗi OBS giữ journal để thử lại.
    pub async fn restore(&self) -> Result<RestoreOutcome, DuckError> {
        let mut active = self.active.lock().await;
        let Some(ducked) = active.as_ref() else {
            return Ok(RestoreOutcome::NothingToRestore);
        };
        self.mixer
            .set_volume_db(&ducked.input, ducked.original_db)
            .await?;
        remove_journal(&self.journal)?;
        *active = None;
        Ok(RestoreOutcome::Restored)
    }
}

fn read_journal(path: &PathBuf) -> Result<Option<Ducked>, DuckError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(DuckError::Journal),
    };
    let value: Value = serde_json::from_str(&text).map_err(|_| DuckError::Journal)?;
    let input = value
        .get("input")
        .and_then(Value::as_str)
        .ok_or(DuckError::Journal)?;
    let original_db = value
        .get("original_db")
        .and_then(Value::as_f64)
        .filter(|db| db.is_finite() && (MIN_VOLUME_DB..=MAX_VOLUME_DB).contains(db))
        .ok_or(DuckError::Journal)?;
    Ok(Some(Ducked {
        input: input.to_owned(),
        original_db,
    }))
}

fn write_journal(path: &PathBuf, ducked: &Ducked) -> Result<(), DuckError> {
    let temporary = path.with_extension("tmp");
    let body = json!({ "input": ducked.input, "original_db": ducked.original_db }).to_string();
    std::fs::write(&temporary, body)
        .and_then(|()| std::fs::rename(&temporary, path))
        .map_err(|_| DuckError::Journal)
}

fn remove_journal(path: &PathBuf) -> Result<(), DuckError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(DuckError::Journal),
    }
}
