use super::{Harness, TestResult, finish_session, start_answer_window};
use live_quiz_event_simulator::{Burst, HttpSink, Scenario, SinkError, TimedEvent, generate};
use serde_json::json;
use std::time::Duration;
use tokio::time::{Instant, sleep_until, timeout_at};

struct LoadProfile {
    name: &'static str,
    batch_size: usize,
    interval: Duration,
    expected_participants: Option<usize>,
}

#[tokio::test]
#[ignore = "real-time system load test (60 seconds)"]
async fn sustains_100_comments_per_second_for_60_seconds() -> TestResult {
    let timeline = generate(&scenario(6_000, 300, 60_000))?;
    verify_load(
        timeline,
        LoadProfile {
            name: "sustained",
            batch_size: 100,
            interval: Duration::from_secs(1),
            expected_participants: None,
        },
    )
    .await
}

#[tokio::test]
#[ignore = "real-time system load test (two-second budget)"]
async fn buffers_1000_burst_comments_within_two_seconds() -> TestResult {
    let mut burst = scenario(0, 300, 2_000);
    burst.burst = Some(Burst {
        comments: 1_000,
        window_ms: 2_000,
    });
    let timeline = generate(&burst)?;
    verify_load(
        timeline,
        LoadProfile {
            name: "burst",
            batch_size: 1_000,
            interval: Duration::from_secs(2),
            expected_participants: None,
        },
    )
    .await
}

#[tokio::test]
#[ignore = "system load test against the full session participant capacity"]
async fn retains_10000_distinct_participants_in_one_session() -> TestResult {
    let mut timeline = generate(&scenario(10_000, 10_000, 60_000))?;
    // Sampling users with replacement leaves gaps. Assign one stable identity per comment.
    for (user, timed) in timeline.iter_mut().enumerate() {
        timed.event["user"]["platform_user_id"] = json!(format!("sim-user-{user:05}"));
        timed.event["user"]["display_name"] = json!(format!("Viewer {user}"));
    }
    verify_load(
        timeline,
        LoadProfile {
            name: "participants",
            batch_size: 10_000,
            interval: Duration::from_secs(120),
            expected_participants: Some(10_000),
        },
    )
    .await
}

fn scenario(comments: u32, users: u32, duration_ms: u64) -> Scenario {
    Scenario {
        seed: 2026,
        platform: "simulator".into(),
        room_id: "sim-room-1".into(),
        users,
        comments,
        duration_ms,
        correct_answers: vec!["LIGHTER".into()],
        wrong_answers: vec!["MATCH".into()],
        correct_permille: 300,
        spam_permille: 100,
        duplicate_permille: 0,
        burst: None,
    }
}

async fn verify_load(timeline: Vec<TimedEvent>, profile: LoadProfile) -> TestResult {
    let LoadProfile {
        name,
        batch_size,
        interval,
        expected_participants,
    } = profile;
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    let sink = HttpSink::new(
        &format!("http://{}", harness.address),
        harness.control.clone(),
    )?;
    start_answer_window(&harness).await?;

    let mut latencies = Vec::with_capacity(timeline.len());
    let batches = timeline.chunks_exact(batch_size);
    assert!(batches.remainder().is_empty());
    let sustained = batches.len() > 1;
    let started = Instant::now();
    let mut deadline = started;
    for batch in batches {
        sleep_until(deadline).await;
        deadline += interval;
        timeout_at(deadline, async {
            for timed in batch {
                let sent = Instant::now();
                let outcome = sink.send(&timed.event).await?;
                latencies.push(sent.elapsed());
                assert_eq!(outcome.status, "accepted", "{name}: {outcome:?}");
                assert_eq!(outcome.code.as_deref(), Some("answer_buffered"), "{name}");
            }
            Ok::<_, SinkError>(())
        })
        .await
        .map_err(|_| {
            format!(
                "{name}: deadline exceeded after accepting {} of {} comments in {:?}",
                latencies.len(),
                timeline.len(),
                started.elapsed(),
            )
        })??;
        assert!(
            Instant::now() <= deadline,
            "{name}: {} comments completed in {:?}, last batch missed deadline by {:?}",
            latencies.len(),
            started.elapsed(),
            deadline.elapsed(),
        );
    }
    let ingress_elapsed = started.elapsed();
    if sustained {
        sleep_until(deadline).await;
    }
    latencies.sort_unstable();
    let p95 = latencies[(latencies.len() * 95).div_ceil(100) - 1];

    let settlement_started = Instant::now();
    let engine = finish_session(harness).await.map_err(|error| {
        format!(
            "{name}: failed to finish after buffering {} comments in {ingress_elapsed:?}: {error}",
            latencies.len(),
        )
    })?;
    let settlement_elapsed = settlement_started.elapsed();
    let snapshot = engine.snapshot().ok_or("session")?;
    let participants = &snapshot.leaderboard().participants;
    if let Some(expected) = expected_participants {
        assert_eq!(participants.len(), expected);
    }
    let mut scored = participants
        .iter()
        .filter(|p| p.total_score.get() > 0)
        .peekable();
    assert!(scored.peek().is_some());
    assert!(scored.all(|p| p.correct_answers_count.get() == 1));
    eprintln!(
        "simulator load {name}: accepted={} participants={} ingress_elapsed={ingress_elapsed:?} http_p95={p95:?} settlement_elapsed={settlement_elapsed:?}",
        latencies.len(),
        participants.len(),
    );
    Ok(())
}
