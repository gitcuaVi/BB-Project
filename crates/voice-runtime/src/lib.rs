//! Voice Runtime (10): tạo announcement và audio cho kết quả vòng do Engine/Domain đã quyết định.
//! Không chấm điểm, không xác định người thắng, không chặn Game Engine.
pub mod queue;
pub mod synth;
pub mod template;
pub mod username;
pub mod wav;

pub use queue::{
    ArtifactState, EnqueueOutcome, JobId, JobStatus, PlaybackObservation, QueueError, VoiceJob,
    VoiceQueue,
};
pub use synth::{SpeechSynthesizer, SynthesisError};
pub use wav::{WavError, encode_wav};

pub use template::{
    Announcement, AnnouncementKind, MAX_ANNOUNCEMENT_CHARS, TEMPLATE_VERSION, announce,
};
pub use username::{MAX_SPOKEN_GRAPHEMES, MAX_SPOKEN_WORDS, SpokenName, spoken_name};
