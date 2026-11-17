use super::*;

#[test]
fn valid_fixture_corpus_routes_all_event_types_without_gift_scoring_or_status_transition()
-> TestResult {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures/platform-event/valid");
    let mut types = std::collections::HashSet::new();
    for file in std::fs::read_dir(directory)? {
        let fixture: Value = serde_json::from_slice(&std::fs::read(file?.path())?)?;
        let mut message = fixture["message"].clone();
        message["platform"] = json!("simulator");
        message["room_id"] = json!("room-1");
        let mut engine = engine()?;
        let mut queue = ingress(2)?;
        assert_eq!(
            enqueue(&mut queue, &engine, &message, 3000)?,
            EnqueueOutcome::Queued
        );
        let routed = queue.process_next(&mut engine)?.ok_or("routed")?;
        assert!(!matches!(routed, RoutedEvent::Rejected(_)));
        assert_eq!(
            enqueue(&mut queue, &engine, &message, 5000)?,
            EnqueueOutcome::Queued
        );
        assert_eq!(
            queue.process_next(&mut engine)?,
            Some(RoutedEvent::DuplicateEvent)
        );
        types.insert(message["event_type"].as_str().ok_or("type")?.to_owned());
        if message["event_type"] != "comment" {
            assert_eq!(engine.round_view()?.ok_or("view")?.buffered_answers, 0);
        }
        assert!(
            engine
                .snapshot()
                .ok_or("snapshot")?
                .leaderboard()
                .participants
                .iter()
                .all(|p| p.total_score.get() == 0)
        );
        assert_eq!(
            engine.snapshot().ok_or("snapshot")?.state(),
            SessionState::Active
        );
    }
    assert_eq!(types.len(), 8);
    Ok(())
}

#[test]
fn invalid_fixture_corpus_is_quarantined() -> TestResult {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures/platform-event/invalid");
    let engine = engine()?;
    let mut queue = ingress(2)?;
    let mut count = 0;
    for file in std::fs::read_dir(directory)? {
        let fixture: Value = serde_json::from_slice(&std::fs::read(file?.path())?)?;
        assert!(matches!(
            enqueue(&mut queue, &engine, &fixture["message"], 3000)?,
            EnqueueOutcome::Rejected(_)
        ));
        count += 1;
    }
    assert!(count > 0);
    assert_eq!(queue.queued_len(), 0);
    assert_eq!(queue.metrics().rejected_total, count);
    Ok(())
}
