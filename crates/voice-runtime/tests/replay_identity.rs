use live_quiz_domain::{Count, RoundCounts, RoundResult};
use live_quiz_voice_runtime::{
    EnqueueOutcome, JobId, QueueError, VoiceJobRequest, VoiceQueue, announce,
};

#[test]
fn engine_replay_identity_works_without_volatile_history_and_remains_deduplicated()
-> Result<(), Box<dyn std::error::Error>> {
    let announcement = announce(&RoundResult::new(
        "LIGHTER".into(),
        None,
        None,
        RoundCounts {
            correct_users_count: Count::new(0)?,
            unique_participants_count: Count::new(0)?,
            accepted_comment_count: Count::new(0)?,
        },
    )?);
    let root = JobId::new("round-1")?;
    let replay = JobId::new("replay-command")?;
    let request = VoiceJobRequest {
        id: replay.clone(),
        session_id: "session-1".into(),
        round_id: "round-1".into(),
        announcement,
        replay_of: Some(root.clone()),
    };
    let mut queue = VoiceQueue::new(8);
    assert_eq!(queue.replay(&root), Err(QueueError::NotReplayable));
    assert_eq!(queue.enqueue_job(request.clone())?, EnqueueOutcome::Queued);
    assert_eq!(queue.job(&replay).ok_or("job")?.replay_of, Some(root));
    queue.time_out(&replay);
    assert_eq!(
        queue.enqueue_job(request.clone())?,
        EnqueueOutcome::Duplicate
    );
    let invalid = VoiceJobRequest {
        replay_of: Some(replay),
        ..request
    };
    assert_eq!(queue.enqueue_job(invalid), Err(QueueError::InvalidId));
    Ok(())
}
