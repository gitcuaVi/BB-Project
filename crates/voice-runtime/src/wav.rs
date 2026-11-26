//! Framing audio theo voice playback v1: một WAV hoàn chỉnh, PCM s16le mono 24 kHz, header
//! canonical 44 byte, không chunk phụ. Local API kiểm lại cùng invariant trước khi phục vụ.

pub const SAMPLE_RATE_HZ: u32 = 24_000;
/// 30 giây ở 24 kHz.
pub const MAX_SAMPLES: usize = 720_000;
const HEADER_BYTES: usize = 44;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavError {
    Empty,
    TooLong,
    NotCanonical,
}
impl std::fmt::Display for WavError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "voice audio has no samples",
            Self::TooLong => "voice audio exceeds 30 seconds",
            Self::NotCanonical => "WAV must be canonical PCM s16le mono 24 kHz",
        })
    }
}
impl std::error::Error for WavError {}

/// PCM mono 24 kHz → WAV bytes (1–720000 sample).
pub fn encode_wav(samples: &[i16]) -> Result<Vec<u8>, WavError> {
    if samples.is_empty() {
        return Err(WavError::Empty);
    }
    if samples.len() > MAX_SAMPLES {
        return Err(WavError::TooLong);
    }
    // ≤ 1.440.000 byte nên vừa u32.
    let data_bytes = u32::try_from(samples.len() * 2).map_err(|_| WavError::TooLong)?;
    let mut wav = Vec::with_capacity(HEADER_BYTES + samples.len() * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(data_bytes + 36).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&SAMPLE_RATE_HZ.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE_HZ * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in samples {
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(wav)
}

/// Đọc lại WAV canonical (clip ghi sẵn). File có chunk phụ, stereo, tần số khác → từ chối,
/// để clip luôn ra artifact đúng contract mà không cần resample.
pub fn decode_wav(bytes: &[u8]) -> Result<Vec<i16>, WavError> {
    let data = bytes.get(HEADER_BYTES..).ok_or(WavError::Empty)?;
    if data.is_empty() || data.len() % 2 != 0 {
        return Err(WavError::Empty);
    }
    let samples: Vec<i16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    // So khớp header với bản encode chuẩn của cùng số sample.
    if encode_wav(&samples)?.get(..HEADER_BYTES) != bytes.get(..HEADER_BYTES) {
        return Err(WavError::NotCanonical);
    }
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_ms_of_silence_matches_the_contract_golden_wav() -> Result<(), WavError> {
        let golden =
            include_bytes!("../../../contracts/fixtures/scenarios/voice-playback/short.wav");
        assert_eq!(encode_wav(&[0; 240])?, golden.to_vec());
        Ok(())
    }

    #[test]
    fn rejects_empty_and_over_thirty_seconds_and_encodes_little_endian() -> Result<(), WavError> {
        assert_eq!(encode_wav(&[]), Err(WavError::Empty));
        assert_eq!(
            encode_wav(&vec![0; MAX_SAMPLES + 1]),
            Err(WavError::TooLong)
        );
        assert_eq!(encode_wav(&vec![0; MAX_SAMPLES])?.len(), 1_440_044);
        let wav = encode_wav(&[0x1234, -2])?;
        assert_eq!(wav.get(44..), Some([0x34, 0x12, 0xFE, 0xFF].as_slice()));
        Ok(())
    }

    #[test]
    fn decode_round_trips_and_rejects_non_canonical_files() -> Result<(), WavError> {
        let samples = [1, -1, 300, i16::MIN];
        assert_eq!(decode_wav(&encode_wav(&samples)?)?, samples.to_vec());
        let mut stereo = encode_wav(&samples)?;
        stereo[22] = 2;
        assert_eq!(decode_wav(&stereo), Err(WavError::NotCanonical));
        assert_eq!(decode_wav(&[0; 10]), Err(WavError::Empty));
        Ok(())
    }
}
