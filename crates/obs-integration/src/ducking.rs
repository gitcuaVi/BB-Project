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

/// Lets one connection be shared by the ducker and by callers that also verify inputs.
impl<M: AudioMixer> AudioMixer for std::sync::Arc<M> {
    async fn volume_db(&self, input: &str) -> Result<f64, ObsError> {
        self.as_ref().volume_db(input).await
    }

    async fn set_volume_db(&self, input: &str, db: f64) -> Result<(), ObsError> {
        self.as_ref().set_volume_db(input, db).await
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

    /// The input that a journal says may still be lowered.
    pub async fn pending_input(&self) -> Option<String> {
        self.active
            .lock()
            .await
            .as_ref()
            .map(|ducked| ducked.input.clone())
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

/// A journal is a few dozen bytes; anything larger is not ours.
const MAX_JOURNAL_BYTES: u64 = 4 * 1024;
const MAX_INPUT_NAME_BYTES: usize = 256;

fn read_journal(path: &PathBuf) -> Result<Option<Ducked>, DuckError> {
    let text = match read_bounded(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
            quarantine(path)?;
            return Ok(None);
        }
        Err(_) => return Err(DuckError::Journal),
    };
    match parse_journal(&text) {
        Some(ducked) => Ok(Some(ducked)),
        None => {
            // A torn or edited journal must not block every later connection. The original
            // level it held is lost, which is why it is kept aside rather than deleted.
            quarantine(path)?;
            Ok(None)
        }
    }
}

fn read_bounded(path: &PathBuf) -> std::io::Result<String> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let mut text = String::new();
    file.take(MAX_JOURNAL_BYTES + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_JOURNAL_BYTES {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(text)
}

fn parse_journal(text: &str) -> Option<Ducked> {
    let value: Value = serde_json::from_str(text).ok()?;
    let input = value.get("input")?.as_str()?;
    if input.is_empty() || input.len() > MAX_INPUT_NAME_BYTES || input.chars().any(char::is_control)
    {
        return None;
    }
    let original_db = value
        .get("original_db")?
        .as_f64()
        .filter(|db| db.is_finite() && (MIN_VOLUME_DB..=MAX_VOLUME_DB).contains(db))?;
    Some(Ducked {
        input: input.to_owned(),
        original_db,
    })
}

fn quarantine(path: &PathBuf) -> Result<(), DuckError> {
    let aside = path.with_extension("corrupt");
    std::fs::rename(path, &aside)
        .or_else(|_| std::fs::remove_file(path))
        .map_err(|_| DuckError::Journal)
}

fn write_journal(path: &PathBuf, ducked: &Ducked) -> Result<(), DuckError> {
    use std::io::Write;
    let temporary = path.with_extension("tmp");
    let body = json!({ "input": ducked.input, "original_db": ducked.original_db }).to_string();
    let write = || -> std::io::Result<()> {
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(body.as_bytes())?;
        // Flush to disk before the rename so a power cut cannot leave an empty journal.
        file.sync_all()?;
        std::fs::rename(&temporary, path)
    };
    write().map_err(|_| DuckError::Journal)
}

fn remove_journal(path: &PathBuf) -> Result<(), DuckError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(DuckError::Journal),
    }
}
