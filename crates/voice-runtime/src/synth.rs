//! Provider port tạo audio từ announcement text. OpenAI Realtime (10.03), local TTS và clip
//! ghi sẵn (10.05) implement trait này; runtime gọi nó ngoài Engine worker thread.

/// Lỗi provider đã phân loại; không chứa secret hay payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynthesisError {
    Unavailable,
    Timeout,
    InvalidAudio,
}
impl std::fmt::Display for SynthesisError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "speech provider unavailable",
            Self::Timeout => "speech provider timed out",
            Self::InvalidAudio => "speech provider returned invalid audio",
        })
    }
}
impl std::error::Error for SynthesisError {}

/// Blocking: được gọi trên thread riêng của voice runtime, không bao giờ trên Engine worker.
pub trait SpeechSynthesizer: Send + Sync + 'static {
    /// PCM s16 mono 24 kHz, 1–720000 sample.
    fn synthesize(&self, text: &str) -> Result<Vec<i16>, SynthesisError>;
    /// true → Overlay phải hiển thị nhãn giọng AI.
    fn is_ai_voice(&self) -> bool;
}
