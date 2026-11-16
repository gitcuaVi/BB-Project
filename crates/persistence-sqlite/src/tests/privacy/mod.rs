mod deletion;
mod export;
mod migrations;
mod retention;

use super::repository::settlement;
use super::{TestResult, seed_session};
use crate::privacy::{RetentionBatchSize, RetentionPolicy, RetentionTime, SessionDeletion};
use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::ids::ClockEpochId;
use live_quiz_domain::recovery::SessionRecoveryRepository;
use live_quiz_domain::repository::RoundResultRepository;
use live_quiz_domain::{Leaderboard, SessionId};

fn now() -> Result<RetentionTime, live_quiz_domain::ValidationError> {
    RetentionTime::from_unix_seconds(1_794_787_200)
}
fn batch(size: u32) -> Result<RetentionBatchSize, live_quiz_domain::ValidationError> {
    RetentionBatchSize::new(size)
}
fn session_id() -> Result<SessionId, live_quiz_domain::ValidationError> {
    SessionId::new("session-1")
}

fn seed_history(database: &mut LocalDatabase) -> TestResult {
    seed_session(database)?;
    let settlement = settlement("round-1", &mut Leaderboard::new())?;
    database.commit_round(&settlement)?;
    database.checkpoint_session(&session_id()?, &ClockEpochId::new("runtime-1")?)?;
    database.connection.execute_batch(
        "INSERT INTO answers (session_id,round_id,platform,event_id,platform_user_id,is_correct,reason_code,response_time_ms,score)
         VALUES ('session-1','round-1','simulator','event-1','viewer-1',1,'correct',1000,100);
         INSERT INTO voice_jobs (voice_job_id,session_id,round_id,status) VALUES ('voice-1','session-1','round-1','completed');
         UPDATE live_sessions SET session_state='completed',ended_at='2026-11-15T00:00:00.000Z';",
    )?;
    Ok(())
}

fn add_session(
    database: &LocalDatabase,
    id: &str,
    state: &str,
    ended_at: Option<&str>,
) -> rusqlite::Result<()> {
    database.connection.execute(
        "INSERT INTO live_sessions(session_id,package_id,session_state,started_at,ended_at)
         VALUES (?1,'package-1',?2,'2026-11-14T00:00:00.000Z',?3)",
        rusqlite::params![id, state, ended_at],
    )?;
    Ok(())
}

fn count(database: &LocalDatabase, table: &str) -> rusqlite::Result<i64> {
    // All callers pass test-owned table constants, never application/user input.
    database
        .connection
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
}

#[test]
fn privacy_policy_validates_ranges_and_persists_across_restart() -> TestResult {
    assert!(RetentionPolicy::new(8761, 720).is_err());
    assert!(RetentionPolicy::new(0, 87601).is_err());
    assert!(batch(0).is_err());
    assert!(batch(101).is_err());
    assert!(RetentionTime::from_unix_seconds(u64::MAX).is_err());
    assert!(
        serde_json::from_str::<RetentionPolicy>(
            r#"{"raw_comment_retention_hours":-1,"completed_session_retention_hours":1}"#
        )
        .is_err()
    );
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("policy.sqlite");
    let policy = RetentionPolicy::new(24, 48)?;
    {
        let mut database = LocalDatabase::open(&path)?;
        assert_eq!(database.retention_policy()?, RetentionPolicy::new(0, 720)?);
        database.set_retention_policy(policy)?;
        database.set_retention_policy(policy)?;
    }
    let database = LocalDatabase::open(path)?;
    assert_eq!(database.retention_policy()?, policy);
    assert_eq!(
        serde_json::from_str::<RetentionPolicy>(&serde_json::to_string(&policy)?)?,
        policy
    );
    // Configuration never creates a raw-comment table/writer.
    let raw_tables: i64 = database.connection.query_row(
        "SELECT COUNT(*) FROM sqlite_schema WHERE type='table' AND name LIKE 'raw%'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(raw_tables, 0);
    Ok(())
}
