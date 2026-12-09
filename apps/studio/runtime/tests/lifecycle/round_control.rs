use super::*;
use live_quiz_domain::RoundState;
use live_quiz_local_api::commands::{NativeSessionError::Rejected, NativeStandings};
use live_quiz_studio_runtime::StudioMode;
use live_quiz_studio_runtime::round_control::{NativeRoundAction as Action, StudioRoundControls};

async fn start_session(root: &Path) -> support::TestResult<StudioRuntime> {
    support::overlay_assets(root)?;
    let profile = StudioMode::Simulator.data_dir(root);
    std::fs::create_dir(&profile)?;
    support::seeded_database(&profile)?.select_installed_pack("package-1")?;
    let runtime = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    assert!(runtime.round_controls().status().await?.is_none());
    runtime
        .simulator_sessions()
        .ok_or("missing Simulator controls")?
        .start()
        .await?;
    Ok(runtime)
}

#[tokio::test]
async fn manual_round_commands_use_engine_state_and_reject_stale_cursors() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let runtime = start_session(folder.path()).await?;
    let controls = runtime.round_controls();
    let idle = controls
        .status()
        .await?
        .ok_or("missing idle round status")?;
    assert_eq!(idle.actions, [Action::Prepare]);
    controls.apply(idle.cursor.clone(), Action::Prepare).await?;
    let prepared = controls.status().await?.ok_or("missing prepared round")?;
    assert_eq!(prepared.round_state, RoundState::Preparing);
    assert_eq!(prepared.actions, [Action::Start, Action::Skip]);
    assert_eq!(
        controls.apply(idle.cursor.clone(), Action::Prepare).await,
        Err(Rejected("round_control_changed"))
    );
    controls
        .apply(prepared.cursor.clone(), Action::Skip)
        .await?;

    // Skip returns to the same phase with a new sequence.
    let skipped = controls
        .status()
        .await?
        .ok_or("missing skipped round status")?;
    assert_eq!(skipped.round_state, RoundState::Idle);
    assert_eq!(
        controls.apply(idle.cursor, Action::Prepare).await,
        Err(Rejected("round_control_changed"))
    );
    controls.apply(skipped.cursor, Action::Prepare).await?;
    let next = controls.status().await?.ok_or("missing next round")?;
    assert_eq!(
        controls.apply(prepared.cursor, Action::Skip).await,
        Err(Rejected("round_control_changed"))
    );
    controls.apply(next.cursor, Action::Start).await?;
    let accepting = timeout(Duration::from_secs(7), wait_for_accepting(&controls)).await??;
    assert_eq!(accepting.actions, [Action::Close, Action::Skip]);
    controls
        .apply(accepting.cursor.clone(), Action::Close)
        .await?;
    assert_eq!(
        controls.apply(accepting.cursor, Action::Close).await,
        Err(Rejected("round_control_changed"))
    );
    runtime.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn status_reports_participants_and_leaderboard_after_a_scored_round() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let runtime = start_session(folder.path()).await?;
    let controls = runtime.round_controls();
    let empty = controls.status().await?.ok_or("missing idle status")?;
    assert_eq!(empty.standings, NativeStandings::default());

    let simulator = runtime
        .simulator_sessions()
        .ok_or("missing Simulator controls")?;
    let session = simulator
        .status()
        .await?
        .session_id
        .ok_or("missing session")?;
    simulator.run_round(&session, "lighter".into()).await?;

    let scored = controls.status().await?.ok_or("missing scored status")?;
    assert_eq!(scored.standings.participants_count, 1);
    assert_eq!(scored.standings.ranked_participants_count, 1);
    let [row] = scored.standings.top.as_slice() else {
        return Err("expected exactly one leaderboard row".into());
    };
    assert_eq!(row.rank, 1);
    assert_eq!(row.correct_answers_count, 1);
    assert!(row.total_score > 0);
    assert!(!row.display_name.is_empty());
    runtime.shutdown().await?;
    Ok(())
}

async fn wait_for_accepting(
    controls: &StudioRoundControls,
) -> support::TestResult<live_quiz_studio_runtime::round_control::NativeRoundStatus> {
    loop {
        let status = controls.status().await?.ok_or("session disappeared")?;
        if status.round_state == RoundState::AcceptingAnswers {
            return Ok(status);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test]
async fn unfinished_round_after_restart_can_be_skipped_but_cannot_be_started() -> support::TestResult
{
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    let runtime = start_session(root).await?;
    let controls = runtime.round_controls();
    controls
        .apply(
            controls.status().await?.ok_or("missing session")?.cursor,
            Action::Prepare,
        )
        .await?;
    runtime.shutdown().await?;

    let restarted = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    let controls = restarted.round_controls();
    let recovery = controls
        .status()
        .await?
        .ok_or("missing restored round status")?;
    assert!(recovery.needs_recovery);
    assert_eq!(recovery.actions, [Action::Skip]);
    assert_eq!(
        controls.apply(recovery.cursor.clone(), Action::Start).await,
        Err(Rejected("invalid_transition"))
    );
    controls.apply(recovery.cursor, Action::Skip).await?;
    let skipped = controls
        .status()
        .await?
        .ok_or("missing skipped round status")?;
    assert!(!skipped.needs_recovery);
    assert_eq!(skipped.actions, [Action::Prepare]);
    restarted.shutdown().await?;
    Ok(())
}
