use super::ack::{ACK_DEDUP_ENTRIES, AckDedup, DedupVerdict, parse_ack};
use super::*;
use live_quiz_domain::{RoundId, SessionId};
use std::path::PathBuf;
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const GOLDEN_WAV: &[u8] =
    include_bytes!("../../../../contracts/fixtures/scenarios/voice-playback/short.wav");

fn fixtures(schema: &str, validity: &str) -> TestResult<Vec<(String, serde_json::Value)>> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures")
        .join(schema)
        .join(validity);
    let mut loaded = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let path = entry?.path();
        let fixture: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        let message = fixture
            .get("message")
            .cloned()
            .ok_or("fixture without message")?;
        loaded.push((path.display().to_string(), message));
    }
    assert!(!loaded.is_empty());
    Ok(loaded)
}

fn artifact(job: &str) -> TestResult<ReadyVoiceArtifact> {
    Ok(ReadyVoiceArtifact::from_wav(
        &SessionId::new("session-1")?,
        &RoundId::new("round-1")?,
        VoiceJobId::new(job)?,
        GOLDEN_WAV.to_vec(),
    )?)
}

#[test]
fn job_key_round_trips_dot_slash_percent_and_unicode_ids() -> TestResult {
    // 256 emoji × 4 byte UTF-8 = 1366 ký tự key, đúng giới hạn trên của contract.
    let longest = "😀".repeat(256);
    for id in ["voice-1", ".", "..", "a/b", "%2e", "giọng/一?job", &longest] {
        let job = VoiceJobId::new(id)?;
        let key = job.job_key();
        assert!(key.len() <= 1366);
        assert_eq!(VoiceJobId::from_job_key(&key), Some(job), "{id}");
    }
    Ok(())
}

#[test]
fn job_key_rejects_padding_non_canonical_bits_alphabet_utf8_and_length() {
    for key in [
        "",
        "A",
        "dm9pY2UtMQ==",
        "dm9pY2UtMQ=",
        "AB",
        "a+b/",
        "_w",
        "a.b",
    ] {
        assert_eq!(VoiceJobId::from_job_key(key), None, "{key}");
    }
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    // 257 code point: key hợp lệ về base64 nhưng ID vượt opaque_id.
    let too_long = URL_SAFE_NO_PAD.encode("a".repeat(257));
    assert_eq!(VoiceJobId::from_job_key(&too_long), None);
    assert_eq!(VoiceJobId::from_job_key(&"A".repeat(1367)), None);
}

#[test]
fn golden_wav_derives_manifest_equal_to_contract_fixtures() -> TestResult {
    for (name, expected) in fixtures("voice-audio-manifest", "valid")? {
        let Some(job) = expected.get("voice_job_id").and_then(|v| v.as_str()) else {
            return Err(format!("{name}: missing voice_job_id").into());
        };
        if expected.get("byte_length") != Some(&serde_json::json!(GOLDEN_WAV.len())) {
            continue; // max-duration fixture mô tả bounds, không có WAV golden tương ứng.
        }
        let actual: serde_json::Value = serde_json::from_slice(artifact(job)?.manifest_json())?;
        assert_eq!(actual, expected, "{name}");
    }
    Ok(())
}

#[test]
fn wav_rejects_non_canonical_header_odd_or_out_of_range_lengths() -> TestResult {
    let session = SessionId::new("s")?;
    let round = RoundId::new("r")?;
    let build = |bytes: Vec<u8>| -> Result<ReadyVoiceArtifact, ArtifactError> {
        ReadyVoiceArtifact::from_wav(
            &session,
            &round,
            VoiceJobId::new("v").map_err(|_| ArtifactError::Header)?,
            bytes,
        )
    };
    let mut wrong_rate = GOLDEN_WAV.to_vec();
    wrong_rate[24] = 0x80; // sample rate byte
    assert_eq!(build(wrong_rate).err(), Some(ArtifactError::Header));
    let mut extra = GOLDEN_WAV.to_vec();
    extra.extend_from_slice(b"LIST");
    assert_eq!(build(extra).err(), Some(ArtifactError::Header));
    let mut odd = GOLDEN_WAV.to_vec();
    odd.push(0);
    assert_eq!(build(odd).err(), Some(ArtifactError::Length));
    assert_eq!(
        build(GOLDEN_WAV[..44].to_vec()).err(),
        Some(ArtifactError::Length)
    );
    assert_eq!(
        build(vec![0; MAX_WAV_BYTES + 2]).err(),
        Some(ArtifactError::Length)
    );
    Ok(())
}

#[test]
fn ack_parser_matches_every_valid_and_invalid_contract_fixture() -> TestResult {
    for (name, message) in fixtures("voice-playback-ack", "valid")? {
        assert!(parse_ack(&serde_json::to_vec(&message)?).is_ok(), "{name}");
    }
    for (name, message) in fixtures("voice-playback-ack", "invalid")? {
        assert!(parse_ack(&serde_json::to_vec(&message)?).is_err(), "{name}");
    }
    Ok(())
}

#[test]
fn ack_parser_rejects_null_failure_code_duplicate_keys_and_oversized_elapsed() {
    let base = r#""schema_version":1,"event_id":"e","session_id":"s","round_id":"r","voice_job_id":"v","client_id":"c","occurred_at":"2026-11-19T10:00:00Z""#;
    for body in [
        format!(
            r#"{{{base},"event_type":"playback_completed","playback_elapsed_ms":5,"failure_code":null}}"#
        ),
        format!(
            r#"{{{base},"event_type":"playback_completed","playback_elapsed_ms":5,"playback_elapsed_ms":6}}"#
        ),
        format!(r#"{{{base},"event_type":"playback_completed","playback_elapsed_ms":30001}}"#),
        format!(r#"{{{base},"event_type":"playback_completed","playback_elapsed_ms":-1}}"#),
    ] {
        assert!(parse_ack(body.as_bytes()).is_err(), "{body}");
    }
    let completed =
        format!(r#"{{{base},"event_type":"playback_completed","playback_elapsed_ms":30000}}"#);
    assert!(parse_ack(completed.as_bytes()).is_ok());
}

#[test]
fn dedup_separates_duplicate_conflict_and_evicts_oldest_beyond_capacity() -> TestResult {
    let started = r#"{"schema_version":1,"event_id":"ack-1","event_type":"playback_started","session_id":"s","round_id":"r","voice_job_id":"v","client_id":"c","occurred_at":"2026-11-19T10:00:00Z","playback_elapsed_ms":0}"#;
    let ack = parse_ack(started.as_bytes()).map_err(|_| "parse")?;
    let mut dedup = AckDedup::default();
    assert_eq!(dedup.check(&ack), DedupVerdict::New);
    dedup.record(ack.clone());
    assert_eq!(dedup.check(&ack), DedupVerdict::Duplicate);
    let conflicting = VoicePlaybackAck {
        observation: PlaybackObservation::Completed {
            elapsed: PlaybackElapsedMs::new(10).ok_or("elapsed")?,
        },
        ..ack.clone()
    };
    assert_eq!(dedup.check(&conflicting), DedupVerdict::Conflict);
    for index in 0..ACK_DEDUP_ENTRIES {
        dedup.record(VoicePlaybackAck {
            event_id: live_quiz_domain::EventId::new(format!("other-{index}"))?,
            ..ack.clone()
        });
    }
    assert_eq!(dedup.check(&ack), DedupVerdict::New);
    Ok(())
}
