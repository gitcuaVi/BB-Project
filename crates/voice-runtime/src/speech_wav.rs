//! Reads the WAV a Windows OneCore voice returns (usually 16 kHz) as 24 kHz contract samples.
use crate::wav::{SAMPLE_RATE_HZ, WavError};
use std::f64::consts::PI;

const PCM_FORMAT: u16 = 1;
const RATES_HZ: std::ops::RangeInclusive<u32> = 8_000..=48_000;
/// Zero crossings of the sinc kernel on each side of a sample.
const KERNEL_REACH: f64 = 16.0;

/// Accepts PCM s16le mono at any common rate and skips chunks that carry no audio.
pub(crate) fn decode_speech_wav(bytes: &[u8]) -> Result<Vec<i16>, WavError> {
    let body = bytes
        .strip_prefix(b"RIFF")
        .and_then(|rest| rest.get(4..))
        .and_then(|rest| rest.strip_prefix(b"WAVE"))
        .ok_or(WavError::NotCanonical)?;
    let mut rate = None;
    let mut rest = body;
    while let Some((id, content, next)) = next_chunk(rest) {
        match id {
            b"fmt " => rate = Some(mono_pcm_rate(content)?),
            b"data" => {
                let rate = rate.ok_or(WavError::NotCanonical)?;
                let (samples, odd_byte) = content.as_chunks::<2>();
                if samples.is_empty() || !odd_byte.is_empty() {
                    return Err(WavError::Empty);
                }
                let samples: Vec<i16> = samples
                    .iter()
                    .map(|pair| i16::from_le_bytes(*pair))
                    .collect();
                return Ok(resample(&samples, rate));
            }
            _ => {}
        }
        rest = next;
    }
    Err(WavError::NotCanonical)
}

/// The id and content of the first chunk, and what follows it.
fn next_chunk(bytes: &[u8]) -> Option<(&[u8; 4], &[u8], &[u8])> {
    let (id, rest) = bytes.split_first_chunk::<4>()?;
    let (size, rest) = rest.split_first_chunk::<4>()?;
    let size = usize::try_from(u32::from_le_bytes(*size)).ok()?;
    let content = rest.get(..size)?;
    // Chunks are aligned to two bytes.
    Some((id, content, rest.get(size + size % 2..).unwrap_or_default()))
}

fn mono_pcm_rate(format: &[u8]) -> Result<u32, WavError> {
    let short = |at: usize| Some(u16::from_le_bytes([*format.get(at)?, *format.get(at + 1)?]));
    let rate = format
        .get(4..)
        .and_then(|rest| rest.first_chunk::<4>())
        .map(|rate| u32::from_le_bytes(*rate));
    match (short(0), short(2), rate, short(14)) {
        (Some(PCM_FORMAT), Some(1), Some(rate), Some(16)) if RATES_HZ.contains(&rate) => Ok(rate),
        _ => Err(WavError::NotCanonical),
    }
}

/// Windowed-sinc interpolation. Plain linear interpolation adds hiss to the s sounds of a 16 kHz
/// voice.
fn resample(samples: &[i16], rate: u32) -> Vec<i16> {
    if rate == SAMPLE_RATE_HZ {
        return samples.to_vec();
    }
    let step = f64::from(rate) / f64::from(SAMPLE_RATE_HZ);
    // Going down, the kernel widens so that nothing above the new limit folds back.
    let cutoff = (1.0 / step).min(1.0);
    let reach = KERNEL_REACH / cutoff;
    let count = samples.len() as u64 * u64::from(SAMPLE_RATE_HZ) / u64::from(rate);
    (0..count)
        .map(|index| {
            let position = index as f64 * step;
            let first = (position - reach).ceil().max(0.0) as usize;
            let last = ((position + reach).floor() as usize).min(samples.len() - 1);
            let mut value = 0.0;
            let mut total = 0.0;
            for (offset, sample) in samples[first..=last].iter().enumerate() {
                let weight = kernel(position - (first + offset) as f64, cutoff, reach);
                value += weight * f64::from(*sample);
                total += weight;
            }
            (value / total).round() as i16
        })
        .collect()
}

fn kernel(distance: f64, cutoff: f64, reach: f64) -> f64 {
    let angle = PI * distance * cutoff;
    let sinc = if angle == 0.0 {
        1.0
    } else {
        angle.sin() / angle
    };
    sinc * (0.5 + 0.5 * (PI * distance / reach).cos())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(rate: u32, channels: u16, extra_chunk: bool, samples: &[i16]) -> Vec<u8> {
        let mut bytes = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        // Windows writes an 18 byte format chunk.
        bytes.extend(18_u32.to_le_bytes());
        bytes.extend(PCM_FORMAT.to_le_bytes());
        bytes.extend(channels.to_le_bytes());
        bytes.extend(rate.to_le_bytes());
        bytes.extend((rate * 2).to_le_bytes());
        bytes.extend([2, 0, 16, 0, 0, 0]);
        if extra_chunk {
            bytes.extend(b"LIST\x03\0\0\0abc\0");
        }
        bytes.extend(b"data");
        bytes.extend((samples.len() as u32 * 2).to_le_bytes());
        bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        bytes
    }

    fn tone(rate: u32, frequency: f64) -> Vec<i16> {
        (0..rate / 2)
            .map(|index| {
                ((f64::from(index) * frequency * 2.0 * PI / f64::from(rate)).sin() * 10_000.0)
                    as i16
            })
            .collect()
    }

    #[test]
    fn reads_the_contract_rate_unchanged_and_skips_other_chunks() {
        let samples = [1, -2, 300, i16::MIN];
        assert_eq!(
            decode_speech_wav(&wav(SAMPLE_RATE_HZ, 1, true, &samples)),
            Ok(samples.to_vec())
        );
    }

    #[test]
    fn a_16_khz_or_48_khz_voice_keeps_its_length_pitch_and_level() -> Result<(), WavError> {
        for rate in [16_000, 22_050, 48_000] {
            for frequency in [200.0, 3_000.0, 6_000.0] {
                let converted = decode_speech_wav(&wav(rate, 1, false, &tone(rate, frequency)))?;
                let expected = tone(SAMPLE_RATE_HZ, frequency);
                assert_eq!(converted.len(), expected.len(), "{rate}");
                // The kernel has less to work with at both ends.
                let worst = converted
                    .iter()
                    .zip(&expected)
                    .skip(100)
                    .take(expected.len() - 200)
                    .map(|(got, want)| (i32::from(*got) - i32::from(*want)).abs())
                    .max();
                assert!(
                    worst < Some(200),
                    "{rate} Hz, {frequency} Hz: off by {worst:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn a_full_scale_voice_does_not_wrap_around() -> Result<(), WavError> {
        let loud = [vec![i16::MAX; 400], vec![i16::MIN; 400]].concat();
        let converted = decode_speech_wav(&wav(16_000, 1, false, &loud))?;
        assert!(converted[..580].iter().all(|sample| *sample > 0));
        assert!(converted[620..].iter().all(|sample| *sample < 0));
        Ok(())
    }

    #[test]
    fn rejects_other_formats_and_truncated_files() {
        let valid = wav(16_000, 1, false, &[1, 2, 3]);
        assert!(decode_speech_wav(&valid).is_ok());
        for broken in [
            wav(16_000, 2, false, &[1, 2]),
            wav(0, 1, false, &[1, 2]),
            wav(192_000, 1, false, &[1, 2]),
            wav(16_000, 1, false, &[]),
            valid[..valid.len() - 1].to_vec(),
            valid[..30].to_vec(),
            b"not a wav".to_vec(),
            Vec::new(),
        ] {
            assert!(decode_speech_wav(&broken).is_err());
        }
    }
}
