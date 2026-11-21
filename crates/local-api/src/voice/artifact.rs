//! Ready immutable WAV artifact. Manifest được suy ra từ bytes đã kiểm tra nên không thể lệch.
use super::VoiceJobId;
use live_quiz_domain::{RoundId, SessionId};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fmt, sync::Arc};

const HEADER_BYTES: usize = 44;
const SAMPLE_RATE_HZ: u32 = 24_000;
const CHANNELS: u16 = 1;
const BITS_PER_SAMPLE: u16 = 16;
const BYTES_PER_SAMPLE: usize = 2;
const SAMPLES_PER_MS: usize = 24;
pub const MAX_SAMPLE_COUNT: usize = 720_000;
pub const MAX_WAV_BYTES: usize = HEADER_BYTES + BYTES_PER_SAMPLE * MAX_SAMPLE_COUNT;
/// Contract giới hạn manifest JSON; ID dài nhất (256 code point × 4 byte) vẫn nằm dưới mức này.
pub(crate) const MAX_MANIFEST_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactError {
    /// Tổng byte ngoài 46..=1440044 hoặc data không chia hết cho 2 byte/sample.
    Length,
    /// Header không đúng canonical RIFF/fmt/data 44 byte của PCM s16le mono 24 kHz.
    Header,
    /// Manifest JSON vượt 4 KiB.
    ManifestTooLarge,
}
impl fmt::Display for ArtifactError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Length => "voice WAV length outside contract v1",
            Self::Header => "voice WAV header is not canonical PCM s16le mono 24 kHz",
            Self::ManifestTooLarge => "voice manifest exceeds 4 KiB",
        })
    }
}
impl std::error::Error for ArtifactError {}

#[derive(Serialize)]
struct ManifestWire<'a> {
    schema_version: u8,
    session_id: &'a str,
    round_id: &'a str,
    voice_job_id: &'a str,
    format: &'static str,
    content_type: &'static str,
    sample_rate_hz: u32,
    channels: u16,
    bits_per_sample: u16,
    sample_count: usize,
    duration_ms: usize,
    byte_length: usize,
    audio_sha256: String,
}

/// Artifact đã ready: WAV canonical và manifest JSON tương ứng. Clone chỉ tăng reference count.
#[derive(Clone)]
pub struct ReadyVoiceArtifact {
    voice_job_id: VoiceJobId,
    wav: Arc<[u8]>,
    manifest_json: Arc<[u8]>,
}
impl fmt::Debug for ReadyVoiceArtifact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadyVoiceArtifact")
            .field("byte_length", &self.wav.len())
            .finish_non_exhaustive()
    }
}
impl ReadyVoiceArtifact {
    /// Kiểm toàn bộ header/length invariants, tính sample_count/duration/SHA-256 từ bytes.
    pub fn from_wav(
        session_id: &SessionId,
        round_id: &RoundId,
        voice_job_id: VoiceJobId,
        wav: impl Into<Arc<[u8]>>,
    ) -> Result<Self, ArtifactError> {
        let wav = wav.into();
        let sample_count = validate_wav(&wav)?;
        let manifest = ManifestWire {
            schema_version: 1,
            session_id: session_id.as_str(),
            round_id: round_id.as_str(),
            voice_job_id: voice_job_id.as_str(),
            format: "wav_pcm_s16le",
            content_type: "audio/wav",
            sample_rate_hz: SAMPLE_RATE_HZ,
            channels: CHANNELS,
            bits_per_sample: BITS_PER_SAMPLE,
            sample_count,
            duration_ms: sample_count.div_ceil(SAMPLES_PER_MS),
            byte_length: wav.len(),
            audio_sha256: hex_lower(&Sha256::digest(&wav)),
        };
        // Serialize struct chỉ gồm string/integer nên không thể lỗi; vẫn map lỗi để không panic.
        let manifest_json =
            serde_json::to_vec(&manifest).map_err(|_| ArtifactError::ManifestTooLarge)?;
        if manifest_json.len() > MAX_MANIFEST_BYTES {
            return Err(ArtifactError::ManifestTooLarge);
        }
        Ok(Self {
            voice_job_id,
            wav,
            manifest_json: manifest_json.into(),
        })
    }
    pub fn voice_job_id(&self) -> &VoiceJobId {
        &self.voice_job_id
    }
    pub fn wav(&self) -> &Arc<[u8]> {
        &self.wav
    }
    pub fn manifest_json(&self) -> &Arc<[u8]> {
        &self.manifest_json
    }
}

fn validate_wav(wav: &[u8]) -> Result<usize, ArtifactError> {
    let data_bytes = wav
        .len()
        .checked_sub(HEADER_BYTES)
        .ok_or(ArtifactError::Length)?;
    if wav.len() > MAX_WAV_BYTES || data_bytes == 0 || data_bytes % BYTES_PER_SAMPLE != 0 {
        return Err(ArtifactError::Length);
    }
    if wav.get(..HEADER_BYTES) != Some(canonical_header(data_bytes).as_slice()) {
        return Err(ArtifactError::Header);
    }
    Ok(data_bytes / BYTES_PER_SAMPLE)
}

fn canonical_header(data_bytes: usize) -> Vec<u8> {
    // data_bytes ≤ 1_440_000 đã kiểm ở caller nên phép chuyển u32 không mất dữ liệu.
    let data = u32::try_from(data_bytes).unwrap_or(u32::MAX);
    let block_align = CHANNELS * BITS_PER_SAMPLE / 8;
    let byte_rate = SAMPLE_RATE_HZ * u32::from(block_align);
    let mut header = Vec::with_capacity(HEADER_BYTES);
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&(data.saturating_add(36)).to_le_bytes());
    header.extend_from_slice(b"WAVEfmt ");
    header.extend_from_slice(&16u32.to_le_bytes());
    header.extend_from_slice(&1u16.to_le_bytes());
    header.extend_from_slice(&CHANNELS.to_le_bytes());
    header.extend_from_slice(&SAMPLE_RATE_HZ.to_le_bytes());
    header.extend_from_slice(&byte_rate.to_le_bytes());
    header.extend_from_slice(&block_align.to_le_bytes());
    header.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    header.extend_from_slice(b"data");
    header.extend_from_slice(&data.to_le_bytes());
    header
}

fn hex_lower(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|byte| {
            [
                char::from(DIGITS[usize::from(byte >> 4)]),
                char::from(DIGITS[usize::from(byte & 0x0f)]),
            ]
        })
        .collect()
}
