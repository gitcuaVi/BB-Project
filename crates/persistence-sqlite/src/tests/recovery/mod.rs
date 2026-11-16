mod corruption;
mod restart;

use super::repository::{seed_second_round, settlement};
use super::{TestResult, seed_session};
use crate::LocalDatabase;
use live_quiz_domain::ids::ClockEpochId;
use live_quiz_domain::recovery::{CheckpointWrite, EventSequence, SessionRecoveryRepository};
use live_quiz_domain::repository::{RoundResultRepository, RoundSettlement};
use live_quiz_domain::{Leaderboard, SessionId};

fn session_id() -> Result<SessionId, live_quiz_domain::ValidationError> {
    SessionId::new("session-1")
}
fn epoch() -> Result<ClockEpochId, live_quiz_domain::ValidationError> {
    ClockEpochId::new("runtime-1")
}
fn sequence(value: u64) -> Result<EventSequence, live_quiz_domain::ValidationError> {
    EventSequence::new(value)
}

fn two_rounds(
    database: &mut LocalDatabase,
) -> Result<(RoundSettlement, RoundSettlement, Leaderboard), Box<dyn std::error::Error>> {
    seed_session(database)?;
    seed_second_round(database)?;
    let mut board = Leaderboard::new();
    let first = settlement("round-1", &mut board)?;
    database.commit_round(&first)?;
    let second = settlement("round-2", &mut board)?;
    database.commit_round(&second)?;
    Ok((first, second, board))
}

#[test]
fn replays_the_full_journal_without_mutating_projections() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    let (first, second, board) = two_rounds(&mut database)?;
    let report = database.recover_session(&session_id()?)?;
    assert!(report.snapshot.is_none());
    assert!(report.rejected_snapshots.is_empty());
    assert_eq!(report.state.last_event_sequence(), sequence(2)?);
    assert_eq!(
        report.state.results().get(first.round_id()),
        Some(first.result())
    );
    assert_eq!(
        report.state.results().get(second.round_id()),
        Some(second.result())
    );
    assert_eq!(report.state.leaderboard(), &board.snapshot());
    assert_eq!(database.recover_session(&session_id()?)?, report);
    let count: i64 =
        database
            .connection
            .query_row("SELECT COUNT(*) FROM snapshots", [], |row| row.get(0))?;
    assert_eq!(count, 0);
    Ok(())
}

#[test]
fn empty_session_checkpoint_is_idempotent_and_clock_epoch_is_preserved() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    assert_eq!(
        database.checkpoint_session(&session_id()?, &epoch()?)?,
        CheckpointWrite::Stored(sequence(1)?)
    );
    assert_eq!(
        database.checkpoint_session(&session_id()?, &epoch()?)?,
        CheckpointWrite::AlreadyStored(sequence(1)?)
    );
    let report = database.recover_session(&session_id()?)?;
    assert!(report.state.results().is_empty());
    assert_eq!(report.state.last_event_sequence(), EventSequence::ZERO);
    assert_eq!(
        report
            .snapshot
            .as_ref()
            .map(|snapshot| &snapshot.clock_epoch_id),
        Some(&epoch()?)
    );
    assert_eq!(
        database.checkpoint_session(&session_id()?, &ClockEpochId::new("runtime-2")?)?,
        CheckpointWrite::Stored(sequence(2)?)
    );
    assert_eq!(
        database.recover_session(&session_id()?)?.state,
        report.state
    );
    Ok(())
}

#[test]
fn missing_session_is_a_typed_error_for_both_operations() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    assert!(matches!(
        database.recover_session(&session_id()?),
        Err(crate::PersistenceError::SessionNotFound)
    ));
    assert!(matches!(
        database.checkpoint_session(&session_id()?, &epoch()?),
        Err(crate::PersistenceError::SessionNotFound)
    ));
    Ok(())
}

#[test]
fn sha256_matches_published_known_vector() {
    assert_eq!(
        crate::snapshots::checksum("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
