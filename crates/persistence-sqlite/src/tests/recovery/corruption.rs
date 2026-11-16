use super::*;
use crate::PersistenceError;
use live_quiz_domain::recovery::{RecoveryReport, SnapshotRejectionReason as Rejection};

fn snapshot_history() -> Result<(LocalDatabase, RecoveryReport), Box<dyn std::error::Error>> {
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    seed_second_round(&database)?;
    let mut board = Leaderboard::new();
    let first = settlement("round-1", &mut board)?;
    database.commit_round(&first)?;
    database.checkpoint_session(&session_id()?, &epoch()?)?;
    let second = settlement("round-2", &mut board)?;
    database.commit_round(&second)?;
    database.checkpoint_session(&session_id()?, &epoch()?)?;
    let report = database.recover_session(&session_id()?)?;
    Ok((database, report))
}

#[test]
fn corrupt_latest_then_all_snapshots_fall_back_with_diagnostics() -> TestResult {
    let (mut database, original) = snapshot_history()?;
    database.connection.execute(
        "UPDATE snapshots SET checksum_sha256=?1 WHERE snapshot_version=2",
        ["b".repeat(64)],
    )?;
    let fallback = database.recover_session(&session_id()?)?;
    assert_eq!(fallback.state, original.state);
    assert_eq!(
        fallback
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.snapshot_version),
        Some(sequence(1)?)
    );
    assert_eq!(fallback.rejected_snapshots.len(), 1);
    assert_eq!(
        fallback.rejected_snapshots[0].reason,
        Rejection::ChecksumMismatch
    );
    database
        .connection
        .execute("UPDATE snapshots SET checksum_sha256=?1", ["b".repeat(64)])?;
    let full_replay = database.recover_session(&session_id()?)?;
    assert_eq!(full_replay.state, original.state);
    assert!(full_replay.snapshot.is_none());
    assert_eq!(full_replay.rejected_snapshots.len(), 2);
    assert_eq!(
        database.checkpoint_session(&session_id()?, &epoch()?)?,
        CheckpointWrite::Stored(sequence(3)?)
    );
    assert!(
        database
            .recover_session(&session_id()?)?
            .rejected_snapshots
            .is_empty()
    );
    Ok(())
}

#[test]
fn metadata_and_unsupported_versions_are_rejected_even_with_valid_payload_checksum() -> TestResult {
    for (sql, reason) in [
        (
            "UPDATE snapshots SET clock_epoch_id='other-runtime' WHERE snapshot_version=2",
            Rejection::MetadataMismatch,
        ),
        (
            "UPDATE snapshots SET last_event_sequence=1 WHERE snapshot_version=2",
            Rejection::MetadataMismatch,
        ),
        (
            "UPDATE snapshots SET schema_version=4294967296 WHERE snapshot_version=2",
            Rejection::UnsupportedVersion,
        ),
    ] {
        let (mut database, original) = snapshot_history()?;
        database.connection.execute_batch(sql)?;
        let report = database.recover_session(&session_id()?)?;
        assert_eq!(report.state, original.state);
        assert_eq!(report.rejected_snapshots[0].reason, reason);
    }
    Ok(())
}

#[test]
fn checksum_valid_but_semantically_invalid_payload_falls_back() -> TestResult {
    for mutation in [
        "schema_version",
        "session_id",
        "applied_round_ids",
        "snapshot_version",
        "last_event_sequence",
    ] {
        let (mut database, original) = snapshot_history()?;
        let mut envelope = serde_json::to_value(original.snapshot.as_ref())?;
        let expected_reason = match mutation {
            "schema_version" => {
                envelope[mutation] = 2.into();
                Rejection::UnsupportedVersion
            }
            "session_id" => {
                envelope["state"][mutation] = "other-session".into();
                Rejection::MetadataMismatch
            }
            "applied_round_ids" => {
                envelope["state"]["leaderboard"][mutation] = serde_json::json!([]);
                Rejection::InvalidPayload
            }
            "snapshot_version" => {
                envelope[mutation] = 10.into();
                Rejection::MetadataMismatch
            }
            _ => {
                envelope["state"][mutation] = 0.into();
                Rejection::InvalidPayload
            }
        };
        let payload = serde_json::to_string(&envelope)?;
        database.connection.execute(
            "UPDATE snapshots SET snapshot_json=?1,checksum_sha256=?2 WHERE snapshot_version=2",
            rusqlite::params![payload, crate::snapshots::checksum(&payload)],
        )?;
        let report = database.recover_session(&session_id()?)?;
        assert_eq!(report.state, original.state);
        assert_eq!(
            report.rejected_snapshots[0].reason, expected_reason,
            "{mutation}"
        );
    }
    Ok(())
}

#[test]
fn snapshot_beyond_journal_is_not_used() -> TestResult {
    let (mut database, _) = snapshot_history()?;
    database.connection.execute_batch("DELETE FROM round_results WHERE round_id='round-2'; DELETE FROM event_log WHERE sequence_number=2;")?;
    let report = database.recover_session(&session_id()?)?;
    assert_eq!(report.state.last_event_sequence(), sequence(1)?);
    assert_eq!(
        report.rejected_snapshots[0].reason,
        Rejection::BeyondJournal
    );
    assert_eq!(report.state.results().len(), 1);
    Ok(())
}

#[test]
fn journal_gap_missing_tail_and_unknown_events_fail_closed() -> TestResult {
    for sql in [
        "DELETE FROM event_log WHERE sequence_number=1",
        "DELETE FROM event_log WHERE sequence_number=2",
        "DELETE FROM event_log",
        "UPDATE event_log SET event_type='future_event' WHERE sequence_number=2",
        "UPDATE event_log SET schema_version=4294967296 WHERE sequence_number=2",
        "UPDATE event_log SET event_id='wrong-round' WHERE sequence_number=2",
        "UPDATE event_log SET payload_json='{}' WHERE sequence_number=2",
        "UPDATE event_log SET payload_json=json_set(payload_json,'$.session_id','other-session') WHERE sequence_number=2",
        "UPDATE round_results SET result_json=json_set(result_json,'$.answer','CHANGED') WHERE round_id='round-2'",
    ] {
        let mut database = LocalDatabase::in_memory()?;
        two_rounds(&mut database)?;
        database.connection.execute_batch(sql)?;
        assert!(
            database.recover_session(&session_id()?).is_err(),
            "accepted corrupted journal: {sql}"
        );
        assert!(
            database
                .checkpoint_session(&session_id()?, &epoch()?)
                .is_err(),
            "checkpointed corrupted journal: {sql}"
        );
        let count: i64 =
            database
                .connection
                .query_row("SELECT COUNT(*) FROM snapshots", [], |row| row.get(0))?;
        assert_eq!(count, 0);
    }
    Ok(())
}

#[test]
fn unknown_event_before_a_valid_snapshot_is_not_hidden() -> TestResult {
    let (mut database, _) = snapshot_history()?;
    database.connection.execute(
        "UPDATE event_log SET event_type='future_event' WHERE sequence_number=1",
        [],
    )?;
    assert!(matches!(
        database.recover_session(&session_id()?),
        Err(PersistenceError::RecoveryIntegrity { .. })
    ));
    Ok(())
}

#[test]
fn journal_with_a_gap_cannot_accept_a_new_settlement() -> TestResult {
    for sql in [
        "UPDATE event_log SET sequence_number=2",
        "DELETE FROM event_log",
    ] {
        let mut database = LocalDatabase::in_memory()?;
        seed_session(&database)?;
        seed_second_round(&database)?;
        let mut board = Leaderboard::new();
        let first = settlement("round-1", &mut board)?;
        database.commit_round(&first)?;
        database.connection.execute(sql, [])?;
        let second = settlement("round-2", &mut board)?;
        assert!(matches!(
            database.commit_round(&second),
            Err(PersistenceError::RecoveryIntegrity { .. })
        ));
        assert!(
            database
                .round_result(second.session_id(), second.round_id())?
                .is_none()
        );
        let score: i64 = database.connection.query_row(
            "SELECT total_score FROM leaderboard_entries",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(score, 100);
    }
    Ok(())
}

#[test]
fn oversized_recovery_payloads_are_bounded() -> TestResult {
    let (mut database, original) = snapshot_history()?;
    let oversized =
        serde_json::json!({"padding": "a".repeat(crate::event_log::MAX_JSON_BYTES)}).to_string();
    database.connection.execute(
        "UPDATE snapshots SET snapshot_json=?1 WHERE snapshot_version=2",
        [&oversized],
    )?;
    let report = database.recover_session(&session_id()?)?;
    assert_eq!(report.state, original.state);
    assert_eq!(
        report.rejected_snapshots[0].reason,
        Rejection::PayloadTooLarge
    );
    database.connection.execute(
        "UPDATE event_log SET payload_json=?1 WHERE sequence_number=2",
        [&oversized],
    )?;
    assert!(matches!(
        database.recover_session(&session_id()?),
        Err(PersistenceError::PayloadTooLarge)
    ));
    Ok(())
}
