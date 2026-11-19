use super::*;

#[test]
fn corrupt_latest_snapshot_falls_back_and_reports_reason() -> TestResult {
    for mutation in [
        "UPDATE runtime_snapshots SET checksum_sha256=printf('%064d',0) WHERE snapshot_number=(SELECT MAX(snapshot_number) FROM runtime_snapshots)",
        "UPDATE runtime_snapshots SET schema_version=99 WHERE snapshot_number=(SELECT MAX(snapshot_number) FROM runtime_snapshots)",
        "UPDATE runtime_snapshots SET round_sequence=999 WHERE snapshot_number=(SELECT MAX(snapshot_number) FROM runtime_snapshots)",
    ] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let engine = at(database, RoundState::ShowingResult)?;
        let before = engine.snapshot();
        let database = engine.into_store();
        database.connection.execute_batch(mutation)?;
        let (restored, report) = SessionEngine::restore(database)?;
        let report = report.ok_or("report")?;
        assert_eq!(report.rejected_snapshots.len(), 1);
        assert!(report.selected_snapshot.is_some());
        assert!(report.replayed_transitions > 0);
        assert_eq!(restored.snapshot(), before);
    }
    Ok(())
}

#[test]
fn all_snapshots_invalid_or_absent_replays_full_authoritative_journal() -> TestResult {
    for absent in [false, true] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let engine = at(database, RoundState::ShowingResult)?;
        let before = engine.snapshot();
        let database = engine.into_store();
        database.connection.execute_batch(if absent {
            "DELETE FROM runtime_snapshots"
        } else {
            "UPDATE runtime_snapshots SET checksum_sha256=printf('%064d',0)"
        })?;
        let (restored, report) = SessionEngine::restore(database)?;
        let report = report.ok_or("report")?;
        assert_eq!(report.selected_snapshot, None);
        assert_eq!(report.rejected_snapshots.is_empty(), absent);
        assert_eq!(restored.snapshot(), before);
    }
    Ok(())
}

#[test]
fn snapshot_cannot_hide_missing_or_corrupt_journal() -> TestResult {
    for mutation in [
        "DELETE FROM round_audit WHERE round_sequence=2",
        "UPDATE session_audit SET checksum_sha256=printf('%064d',0)",
        "DELETE FROM round_audit WHERE round_sequence=(SELECT MAX(round_sequence) FROM round_audit)",
    ] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let engine = at(database, RoundState::ShowingResult)?;
        let database = engine.into_store();
        database.connection.execute_batch(mutation)?;
        assert!(SessionEngine::restore(database).is_err());
    }
    Ok(())
}

#[test]
fn stale_checkpoint_writer_and_forged_scores_are_rejected() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("stale.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut first = at(database, RoundState::Idle)?;
    let (mut stale, _) = SessionEngine::restore(LocalDatabase::open(&path)?)?;
    first.execute_round(prepare()?, clock(0)?, RoundTiming::standard()?)?;
    assert!(stale.checkpoint_runtime().is_err());
    let mut forged = RuntimeSnapshot {
        schema_version: 1,
        session: first.snapshot().ok_or("snapshot")?,
        round: None,
    };
    // A nonzero round cursor cannot be checkpointed with its round state removed.
    assert!(forged.validate().is_err());
    forged.schema_version = 99;
    assert!(forged.validate().is_err());
    Ok(())
}

#[test]
fn runtime_migration_rolls_back_on_failure_and_reapplies_without_old_schema_changes() -> TestResult
{
    let mut database = LocalDatabase::in_memory()?;
    database.migrate_to(5)?;
    database
        .connection
        .execute_batch("CREATE TABLE runtime_snapshots(collision TEXT)")?;
    assert!(database.migrate_to(6).is_err());
    assert_eq!(database.schema_version()?, 5);
    database
        .connection
        .execute_batch("DROP TABLE runtime_snapshots")?;
    database.migrate_to(6)?;
    database.migrate_to(5)?;
    database.migrate_to(6)?;
    assert_eq!(count(&database, "runtime_snapshots")?, 0);
    Ok(())
}

#[test]
fn terminal_history_deletion_cascades_runtime_snapshots() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = at(database, RoundState::AcceptingAnswers)?;
    engine.execute(abort("session-1")?, time()?)?;
    let mut database = engine.into_store();
    assert!(count(&database, "runtime_snapshots")? > 0);
    database.delete_local_session(&SessionId::new("session-1")?)?;
    assert_eq!(count(&database, "runtime_snapshots")?, 0);
    Ok(())
}

#[test]
fn valid_checksum_does_not_allow_snapshot_to_change_committed_scores() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let engine = at(database, RoundState::ShowingResult)?;
    let before = engine.snapshot();
    let database = engine.into_store();
    let payload: String = database.connection.query_row(
        "SELECT snapshot_json FROM runtime_snapshots ORDER BY snapshot_number DESC LIMIT 1",
        [],
        |row| row.get(0),
    )?;
    let mut snapshot: serde_json::Value = serde_json::from_str(&payload)?;
    snapshot["session"]["leaderboard"]["participants"][0]["total_score"] = serde_json::json!(999);
    let payload = serde_json::to_string(&snapshot)?;
    database.connection.execute("UPDATE runtime_snapshots SET snapshot_json=?1,checksum_sha256=?2 WHERE snapshot_number=(SELECT MAX(snapshot_number) FROM runtime_snapshots)",rusqlite::params![payload,crate::snapshots::checksum(&payload)])?;
    let (engine, report) = SessionEngine::restore(database)?;
    assert_eq!(engine.snapshot(), before);
    assert_eq!(report.ok_or("report")?.rejected_snapshots.len(), 1);
    Ok(())
}

#[test]
fn periodic_checkpoint_has_no_raw_answer_or_lost_buffer_replay() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = at(database, RoundState::AcceptingAnswers)?;
    engine.admit_answer(
        AnswerEvent::new(
            EventId::new("private-answer")?,
            RoundId::new("round-1")?,
            participant()?,
            AnswerText::new("private-chat-token-must-not-persist")?,
            MonotonicMs::new(5000)?,
        ),
        &clock(0)?.epoch,
    )?;
    engine.checkpoint_runtime()?;
    let database = engine.into_store();
    let contains: bool = database.connection.query_row("SELECT EXISTS(SELECT 1 FROM runtime_snapshots WHERE snapshot_json LIKE '%private-chat-token-must-not-persist%')",[],|row|row.get(0))?;
    assert!(!contains);
    let (mut engine, _) = SessionEngine::restore(database)?;
    assert!(engine.poll_round(clock(13001)?).is_err());
    engine.continue_recovered(CommandId::new("continue")?)?;
    assert!(
        engine
            .snapshot()
            .ok_or("snapshot")?
            .leaderboard()
            .applied_round_ids
            .is_empty()
    );
    Ok(())
}
