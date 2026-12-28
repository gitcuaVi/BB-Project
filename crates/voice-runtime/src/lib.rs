//! Voice Runtime (10): tạo announcement và audio cho kết quả vòng do Engine/Domain đã quyết định.
//! Không chấm điểm, không xác định người thắng, không chặn Game Engine.
pub mod fallback;
pub mod queue;
#[cfg(any(windows, test))]
mod speech_wav;
pub mod synth;
pub mod template;
pub mod username;
pub mod wav;
pub mod windows_tts;

pub use fallback::{BreakerPolicy, BreakerState, ClipLibrary, FallbackSynthesizer, VoiceHealth};
pub use queue::{
    ArtifactState, EnqueueOutcome, JobId, JobStatus, PlaybackObservation, QueueError, VoiceJob,
    VoiceJobRequest, VoiceQueue,
};
pub use synth::{SpeechSynthesizer, SynthesisError};
pub use wav::{WavError, decode_wav, encode_wav};
pub use windows_tts::{InstalledVoice, VoiceEngine, WindowsTts};

pub use template::{
    Announcement, AnnouncementKind, MAX_ANNOUNCEMENT_CHARS, TEMPLATE_VERSION, announce,
};
pub use username::{MAX_SPOKEN_GRAPHEMES, MAX_SPOKEN_WORDS, SpokenName, spoken_name};
