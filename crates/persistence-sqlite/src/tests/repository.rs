use super::{TestResult, seed_session};
use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::repository::{RoundResultRepository, RoundSettlement, SettlementCommit};
use live_quiz_domain::scoring::ScoreAward;
use live_quiz_domain::{
    Count, DisplayName, DurationMs, EventId, Leaderboard, MonotonicMs, Participant, ParticipantKey,
    Platform, RoundCounts, RoundId, RoundResult, RoundWinner, Score, SessionId, UserId,
};

pub(super) fn settlement(
    round_id: &str,
    board: &mut Leaderboard,
) -> Result<RoundSettlement, Box<dyn std::error::Error>> {
    let participant = Participant::new(
        ParticipantKey {
            platform: Platform::Simulator,
            user_id: UserId::new("viewer-1")?,
        },
        DisplayName::new("Viewer")?,
        None,
    );
    let round_id = RoundId::new(round_id)?;
    let score = Score::new(100)?;
    let response_time = DurationMs::new(1000)?;
    board.apply_round(
        &round_id,
        &[ScoreAward {
            participant: participant.clone(),
            round_score: score,
            response_time,
            event_id: EventId::new(round_id.as_str())?,
            received_at: MonotonicMs::new(1000)?,
        }],
    )?;
    Ok(RoundSettlement::new(
        SessionId::new("session-1")?,
        round_id,
        RoundResult::new(
            "LIGHTER".to_owned(),
            None,
            Some(RoundWinner::new(participant, response_time, score)?),
            RoundCounts {
                correct_users_count: Count::new(1)?,
                unique_participants_count: Count::new(1)?,
                accepted_comment_count: Count::new(1)?,
            },
        )?,
        board,
    )?)
}

pub(super) fn seed_second_round(database: &LocalDatabase) -> rusqlite::Result<usize> {
    database.connection.execute(
        "INSERT INTO rounds (round_id,session_id,package_id,question_id,round_number,round_state,clock_epoch_id)
         VALUES ('round-2','session-1','package-1','question-1',2,'scoring','runtime-1')", [],
    )
}

fn score(database: &LocalDatabase) -> rusqlite::Result<i64> {
    database.connection.query_row(
        "SELECT total_score FROM leaderboard_entries WHERE session_id='session-1'",
        [],
        |row| row.get(0),
    )
}

#[test]
fn stores_complete_participation_when_nobody_answers_correctly() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    let mut board = Leaderboard::new();
    for platform in [Platform::Simulator, Platform::Youtube] {
        for number in 0..30 {
            board.record_participation(&Participant::new(
                ParticipantKey {
                    platform,
                    user_id: UserId::new(format!("viewer-{number}"))?,
                },
                DisplayName::new("Viewer")?,
                None,
            ));
        }
    }
    let round_id = RoundId::new("round-1")?;
    board.apply_round(&round_id, &[])?;
    let result = RoundResult::new(
        "LIGHTER".to_owned(),
        None,
        None,
        RoundCounts {
            correct_users_count: Count::ZERO,
            unique_participants_count: Count::new(60)?,
            accepted_comment_count: Count::new(60)?,
        },
    )?;
    let settlement = RoundSettlement::new(SessionId::new("session-1")?, round_id, result, &board)?;
    database.commit_round(&settlement)?;
    let (count, total): (i64, i64) = database.connection.query_row(
        "SELECT COUNT(*),SUM(total_score) FROM leaderboard_entries",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    assert_eq!((count, total), (60, 0));
    Ok(())
}

#[test]
fn commits_result_projection_and_receipt_and_reads_by_session() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    let settlement = settlement("round-1", &mut Leaderboard::new())?;
    assert_eq!(
        database.commit_round(&settlement)?,
        SettlementCommit::Committed
    );
    assert_eq!(
        database.round_result(settlement.session_id(), settlement.round_id())?,
        Some(settlement.result().clone())
    );
    assert!(
        database
            .round_result(&SessionId::new("other-session")?, settlement.round_id())?
            .is_none()
    );
    assert_eq!(score(&database)?, 100);
    let (sequence, event_type, version, payload, utc): (i64, String, u32, String, String) = database.connection.query_row(
        "SELECT sequence_number,event_type,schema_version,payload_json,occurred_at FROM event_log", [],
        |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?)),
    )?;
    assert_eq!(sequence, 1);
    assert_eq!(event_type, "round_result_committed");
    assert_eq!(version, 1);
    assert_eq!(payload, serde_json::to_string(&settlement)?);
    assert!(utc.ends_with('Z'));
    // Storage does not transition the round on the Engine's behalf.
    let state: String =
        database
            .connection
            .query_row("SELECT round_state FROM rounds", [], |row| row.get(0))?;
    assert_eq!(state, "preparing");
    Ok(())
}

#[test]
fn retry_after_reopen_does_not_overwrite_later_leaderboard() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("settlements.sqlite");
    let mut board = Leaderboard::new();
    let first = settlement("round-1", &mut board)?;
    let second = settlement("round-2", &mut board)?;
    {
        let mut database = LocalDatabase::open(&path)?;
        seed_session(&database)?;
        seed_second_round(&database)?;
        database.commit_round(&first)?;
        database.commit_round(&second)?;
    }
    let mut database = LocalDatabase::open(&path)?;
    assert_eq!(
        database.commit_round(&first)?,
        SettlementCommit::AlreadyCommitted
    );
    assert_eq!(score(&database)?, 200);
    let (count, last): (i64, i64) = database.connection.query_row(
        "SELECT COUNT(*),MAX(sequence_number) FROM event_log",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    assert_eq!((count, last), (2, 2));
    assert_eq!(
        database.round_result(first.session_id(), second.round_id())?,
        Some(second.result().clone())
    );
    Ok(())
}

#[test]
fn rejects_changed_receipt_and_stale_projection() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    seed_second_round(&database)?;
    let mut board = Leaderboard::new();
    let first = settlement("round-1", &mut board)?;
    database.commit_round(&first)?;
    let foreign_session = RoundSettlement::new(
        SessionId::new("other-session")?,
        first.round_id().clone(),
        first.result().clone(),
        &board,
    )?;
    assert!(matches!(
        database.commit_round(&foreign_session),
        Err(PersistenceError::SettlementConflict)
    ));
    let second = settlement("round-2", &mut board)?;
    let changed_first = RoundSettlement::new(
        first.session_id().clone(),
        first.round_id().clone(),
        first.result().clone(),
        &board,
    )?;
    assert!(matches!(
        database.commit_round(&changed_first),
        Err(PersistenceError::SettlementConflict)
    ));
    let stale_second = settlement("round-2", &mut Leaderboard::new())?;
    assert!(matches!(
        database.commit_round(&stale_second),
        Err(PersistenceError::SettlementConflict)
    ));
    assert_eq!(score(&database)?, 100);
    assert_eq!(database.commit_round(&second)?, SettlementCommit::Committed);
    Ok(())
}

#[test]
fn statement_failures_roll_back_result_leaderboard_and_event() -> TestResult {
    for trigger in [
        "CREATE TRIGGER fail_settlement BEFORE DELETE ON leaderboard_entries BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_settlement BEFORE INSERT ON leaderboard_entries BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_settlement BEFORE INSERT ON event_log BEGIN SELECT RAISE(ABORT,'injected'); END;",
    ] {
        let mut database = LocalDatabase::in_memory()?;
        seed_session(&database)?;
        seed_second_round(&database)?;
        let mut board = Leaderboard::new();
        let first = settlement("round-1", &mut board)?;
        let second = settlement("round-2", &mut board)?;
        database.commit_round(&first)?;
        database.connection.execute_batch(trigger)?;
        assert!(matches!(
            database.commit_round(&second),
            Err(PersistenceError::Sqlite { .. })
        ));
        assert!(
            database
                .round_result(second.session_id(), second.round_id())?
                .is_none()
        );
        assert_eq!(score(&database)?, 100);
        let count: i64 =
            database
                .connection
                .query_row("SELECT COUNT(*) FROM event_log", [], |row| row.get(0))?;
        assert_eq!(count, 1);
        database
            .connection
            .execute_batch("DROP TRIGGER fail_settlement")?;
        assert_eq!(database.commit_round(&second)?, SettlementCommit::Committed);
        assert_eq!(score(&database)?, 200);
    }
    Ok(())
}

#[test]
fn missing_round_and_event_id_collision_leave_no_partial_writes() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    let missing = settlement("missing-round", &mut Leaderboard::new())?;
    assert!(matches!(
        database.commit_round(&missing),
        Err(PersistenceError::Sqlite { .. })
    ));
    database.connection.execute_batch(
        "INSERT INTO event_log VALUES ('session-1',1,'round-1','another_event',1,'2026-11-16T00:00:00Z','{}');",
    )?;
    let first = settlement("round-1", &mut Leaderboard::new())?;
    assert!(matches!(
        database.commit_round(&first),
        Err(PersistenceError::RecoveryIntegrity { .. })
    ));
    assert!(
        database
            .round_result(first.session_id(), first.round_id())?
            .is_none()
    );
    let count: i64 =
        database
            .connection
            .query_row("SELECT COUNT(*) FROM leaderboard_entries", [], |row| {
                row.get(0)
            })?;
    assert_eq!(count, 0);
    Ok(())
}

#[test]
fn concurrent_connections_commit_the_same_round_once() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("concurrent.sqlite");
    let first = LocalDatabase::open(&path)?;
    seed_session(&first)?;
    let second = LocalDatabase::open(&path)?;
    let settlement = settlement("round-1", &mut Leaderboard::new())?;
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut threads = Vec::new();
    for mut database in [first, second] {
        let settlement = settlement.clone();
        let barrier = barrier.clone();
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            database.commit_round(&settlement)
        }));
    }
    let mut committed = 0;
    let mut retried = 0;
    for thread in threads {
        match thread.join().map_err(|_| "writer panicked")?? {
            SettlementCommit::Committed => committed += 1,
            SettlementCommit::AlreadyCommitted => retried += 1,
        }
    }
    assert_eq!((committed, retried), (1, 1));
    let database = LocalDatabase::open(&path)?;
    assert_eq!(score(&database)?, 100);
    let count: i64 =
        database
            .connection
            .query_row("SELECT COUNT(*) FROM event_log", [], |row| row.get(0))?;
    assert_eq!(count, 1);
    Ok(())
}

#[test]
fn settlement_requires_applied_round_and_corrupt_result_is_typed_error() -> TestResult {
    let first = settlement("round-1", &mut Leaderboard::new())?;
    assert!(
        RoundSettlement::new(
            first.session_id().clone(),
            first.round_id().clone(),
            first.result().clone(),
            &Leaderboard::new()
        )
        .is_err()
    );
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    database.commit_round(&first)?;
    database
        .connection
        .execute("UPDATE round_results SET result_json='{}'", [])?;
    assert!(matches!(
        database.round_result(first.session_id(), first.round_id()),
        Err(PersistenceError::Serialization { .. })
    ));
    assert!(matches!(
        database.commit_round(&first),
        Err(PersistenceError::SettlementConflict)
    ));
    Ok(())
}

#[test]
fn crash_child() -> TestResult {
    let Some(path) = std::env::var_os("LQS_SETTLEMENT_CRASH_DATABASE") else {
        return Ok(());
    };
    let mut board = Leaderboard::new();
    settlement("round-1", &mut board)?;
    let second = settlement("round-2", &mut board)?;
    let mut database = LocalDatabase::open(path)?;
    database.commit_round(&second)?;
    Err("fault injection did not exit the subprocess".into())
}

#[test]
fn process_exit_before_commit_recovers_without_half_result() -> TestResult {
    for phase in ["result", "leaderboard", "event"] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("crash.sqlite");
        let mut board = Leaderboard::new();
        let first = settlement("round-1", &mut board)?;
        let second = settlement("round-2", &mut board)?;
        {
            let mut database = LocalDatabase::open(&path)?;
            seed_session(&database)?;
            seed_second_round(&database)?;
            database.commit_round(&first)?;
        }
        let output = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "tests::repository::crash_child", "--nocapture"])
            .env("LQS_SETTLEMENT_CRASH_DATABASE", &path)
            .env("LQS_SETTLEMENT_CRASH_PHASE", phase)
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(71),
            "child did not reach {phase}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let mut database = LocalDatabase::open(&path)?;
        assert!(
            database
                .round_result(second.session_id(), second.round_id())?
                .is_none()
        );
        assert_eq!(score(&database)?, 100);
        let count: i64 =
            database
                .connection
                .query_row("SELECT COUNT(*) FROM event_log", [], |row| row.get(0))?;
        assert_eq!(count, 1);
        assert_eq!(database.commit_round(&second)?, SettlementCommit::Committed);
        assert_eq!(score(&database)?, 200);
    }
    Ok(())
}
