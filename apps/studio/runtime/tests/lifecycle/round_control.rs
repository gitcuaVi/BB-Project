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

async fn announcing_round(
    runtime: &StudioRuntime,
) -> support::TestResult<live_quiz_studio_runtime::round_control::NativeRoundStatus> {
    let simulator = runtime
        .simulator_sessions()
        .ok_or("missing Simulator controls")?;
    let session = simulator
        .status()
        .await?
        .session_id
        .ok_or("missing session")?;
    simulator.run_round(&session, "lighter".into()).await?;
    let status = runtime
        .round_controls()
        .status()
        .await?
        .ok_or("missing round status")?;
    assert_eq!(status.round_state, RoundState::Announcing);
    Ok(status)
}

#[tokio::test]
async fn emergency_mute_is_revision_guarded_and_hides_voice_replay() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let runtime = start_session(folder.path()).await?;
    let controls = runtime.round_controls();
    let before = announcing_round(&runtime).await?;
    assert!(before.voice.available);
    assert!(!before.voice.is_muted);
    assert_eq!(before.actions, [Action::CancelVoice]);

    controls
        .set_voice_muted(before.voice.mute_revision, true)
        .await?;
    assert_eq!(
        controls
            .set_voice_muted(before.voice.mute_revision, false)
            .await,
        Err(Rejected("voice_mute_changed"))
    );
    // Muting stops the announcement; the Engine returns to showing the result.
    let muted = controls.status().await?.ok_or("missing muted status")?;
    assert!(muted.voice.is_muted);
    assert_eq!(muted.voice.mute_revision, before.voice.mute_revision + 1);
    assert_eq!(muted.round_state, RoundState::ShowingResult);
    assert_eq!(muted.actions, [Action::Prepare]);
    assert_eq!(
        controls
            .apply(muted.cursor.clone(), Action::ReplayVoice)
            .await,
        Err(Rejected("invalid_transition"))
    );

    controls
        .set_voice_muted(muted.voice.mute_revision, false)
        .await?;
    let unmuted = controls.status().await?.ok_or("missing unmuted status")?;
    assert_eq!(unmuted.actions, [Action::Prepare, Action::ReplayVoice]);
    runtime.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn announcing_signal_follows_the_real_round_and_clears_when_the_voice_is_cancelled()
-> support::TestResult {
    let folder = tempfile::tempdir()?;
    let runtime = start_session(folder.path()).await?;
    let announcing = runtime.voice_announcing();
    assert!(!*announcing.borrow());

    let status = announcing_round(&runtime).await?;
    assert!(
        *announcing.borrow(),
        "the signal must be up while announcing"
    );

    runtime
        .round_controls()
        .apply(status.cursor, Action::CancelVoice)
        .await?;
    assert!(
        !*announcing.borrow(),
        "cancelling the voice ends the announcement, so the music must be restored"
    );
    runtime.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn voice_replay_can_be_cancelled_and_stale_cursors_are_rejected() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let runtime = start_session(folder.path()).await?;
    let controls = runtime.round_controls();
    let first = announcing_round(&runtime).await?;
    assert_eq!(
        controls
            .apply(first.cursor.clone(), Action::ReplayVoice)
            .await,
        Err(Rejected("invalid_transition"))
    );
    controls
        .apply(first.cursor.clone(), Action::CancelVoice)
        .await?;
    let finished = controls.status().await?.ok_or("missing finished round")?;
    assert_eq!(finished.round_state, RoundState::ShowingResult);
    assert_eq!(finished.actions, [Action::Prepare, Action::ReplayVoice]);
    assert_eq!(
        controls.apply(first.cursor, Action::CancelVoice).await,
        Err(Rejected("round_control_changed"))
    );

    controls
        .apply(finished.cursor.clone(), Action::ReplayVoice)
        .await?;
    let replaying = controls.status().await?.ok_or("missing replay status")?;
    assert_eq!(replaying.round_state, RoundState::Announcing);
    assert_eq!(replaying.actions, [Action::CancelVoice]);
    assert_eq!(
        controls.apply(finished.cursor, Action::ReplayVoice).await,
        Err(Rejected("round_control_changed"))
    );
    controls
        .apply(replaying.cursor, Action::CancelVoice)
        .await?;
    let cancelled = controls.status().await?.ok_or("missing cancelled status")?;
    assert_eq!(cancelled.round_state, RoundState::ShowingResult);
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
