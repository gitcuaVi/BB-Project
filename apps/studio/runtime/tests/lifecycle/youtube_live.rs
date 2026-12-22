//! YouTube chat into the real Engine in the Live profile. The chat comes from a scripted
//! transport; everything after the connector (normalizing, ingest, dedup, answer window,
//! scoring) is the real Studio runtime.

use super::*;
use live_quiz_connector_youtube::{
    ChatTransport, TransportError,
    discovery::{Broadcast, LifeCycle},
};
use live_quiz_domain::{Platform, RoundState};
use live_quiz_studio_runtime::round_control::{NativeRoundAction as Action, StudioRoundControls};
use live_quiz_studio_runtime::youtube_live::{LivePhase, LiveStatus, YoutubeLive};
use serde_json::{Value, json};
use std::{collections::VecDeque, future::Future, sync::Arc};
use tokio::sync::Notify;

/// Serves queued pages, holding the first one back until the test says the round is open.
struct GatedTransport {
    pages: VecDeque<Value>,
    gate: Arc<Notify>,
    first: bool,
}

impl ChatTransport for GatedTransport {
    fn fetch(
        &mut self,
        _live_chat_id: &str,
        _page_token: Option<&str>,
    ) -> impl Future<Output = Result<Value, TransportError>> + Send {
        let gate = Arc::clone(&self.gate);
        let wait = std::mem::replace(&mut self.first, false);
        let page = self.pages.pop_front();
        async move {
            if wait {
                gate.notified().await;
            }
            page.ok_or(TransportError {
                status: Some(404),
                reason: Some("liveChatNotFound".to_owned()),
                retry_after_ms: None,
            })
        }
    }
}

fn message(id: &str, channel: &str, name: &str, text: &str) -> Value {
    message_in("chat-1", id, channel, name, text)
}

fn message_in(room: &str, id: &str, channel: &str, name: &str, text: &str) -> Value {
    json!({
        "kind": "youtube#liveChatMessage",
        "id": id,
        "snippet": {
            "type": "textMessageEvent",
            "liveChatId": room,
            "authorChannelId": channel,
            "publishedAt": "2026-12-16T10:00:00.000Z",
            "hasDisplayContent": true,
            "displayMessage": text,
            "textMessageDetails": { "messageText": text }
        },
        "authorDetails": { "channelId": channel, "displayName": name }
    })
}

fn page(next: &str, ended: bool, items: Vec<Value>) -> Value {
    let mut page = json!({
        "kind": "youtube#liveChatMessageListResponse",
        "nextPageToken": next,
        "pollingIntervalMillis": 1000,
        "items": items
    });
    if ended {
        page["offlineAt"] = json!("2026-12-16T11:00:00.000Z");
    }
    page
}

async fn wait_until(
    live: &YoutubeLive,
    done: impl Fn(&LiveStatus) -> bool,
) -> support::TestResult<LiveStatus> {
    timeout(Duration::from_secs(10), async {
        loop {
            let status = live.status();
            if done(&status) {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .map_err(|_| "the chat loop did not reach the expected state".into())
}

async fn wait_for_accepting(controls: &StudioRoundControls) -> support::TestResult {
    timeout(Duration::from_secs(8), async {
        loop {
            let status = controls.status().await?.ok_or("session disappeared")?;
            if status.round_state == RoundState::AcceptingAnswers {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await?
}

fn live_chat() -> support::TestResult<live_quiz_connector_youtube::discovery::LiveChat> {
    Ok(Broadcast::new(
        "broadcast-1",
        "Đố vui",
        Some("chat-1".to_owned()),
        LifeCycle::Live,
    )
    .live_chat()?)
}

#[tokio::test]
async fn the_connector_check_follows_whether_any_platform_is_ready() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    support::seeded_database(root)?.select_installed_pack("package-1")?;
    let mut runtime = StudioRuntime::start(config(root)).await?;
    assert_eq!(
        runtime.platform_readiness().listed(),
        [(Platform::Youtube, false)]
    );

    runtime.set_platform_ready(Platform::Youtube, true);
    assert!(runtime.platform_readiness().is_ready(Platform::Youtube));
    assert!(runtime.preflight().can_start());

    // Another platform going away must not take YouTube's readiness with it.
    runtime.set_platform_ready(Platform::Tiktok, true);
    runtime.set_platform_ready(Platform::Tiktok, false);
    assert!(runtime.preflight().can_start());

    runtime.set_platform_ready(Platform::Youtube, false);
    assert!(!runtime.preflight().can_start());
    runtime.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn youtube_comments_are_scored_by_the_engine_and_a_repeated_comment_counts_once()
-> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    support::seeded_database(root)?.select_installed_pack("package-1")?;
    let mut runtime = StudioRuntime::start(config(root)).await?;
    assert!(!runtime.preflight().can_start(), "no connector yet");
    runtime.set_platform_ready(Platform::Youtube, true);
    assert!(runtime.preflight().can_start());
    let parts = runtime
        .youtube_live_parts()
        .ok_or("missing YouTube parts in the Live profile")?;

    let gate = Arc::new(Notify::new());
    let transport = GatedTransport {
        pages: VecDeque::from([
            page(
                "t1",
                false,
                vec![
                    message("LCC.1", "UC-lan", "Lan", "lighter"),
                    message("LCC.2", "UC-minh", "Minh", "wrong"),
                ],
            ),
            // The same comment arrives again, as it does after a reconnect.
            page(
                "t2",
                true,
                vec![message("LCC.1", "UC-lan", "Lan", "lighter")],
            ),
        ]),
        gate: Arc::clone(&gate),
        first: true,
    };
    let live = YoutubeLive::default();
    let (finished_tx, finished_rx) = std::sync::mpsc::channel();
    let started = live
        .start(parts, live_chat()?, transport, move |status| {
            // Sent once, with the final status, when the loop ends.
            let _ = finished_tx.send(status.clone());
        })
        .await?;
    assert_eq!(started.phase, LivePhase::Running);

    let controls = runtime.round_controls();
    let idle = controls.status().await?.ok_or("session not started")?;
    controls.apply(idle.cursor, Action::Prepare).await?;
    let prepared = controls.status().await?.ok_or("round not prepared")?;
    controls.apply(prepared.cursor, Action::Start).await?;
    wait_for_accepting(&controls).await?;
    gate.notify_one();

    let finished = wait_until(&live, |status| status.phase != LivePhase::Running).await?;
    assert_eq!(finished.phase, LivePhase::Ended, "{finished:?}");
    assert_eq!(finished.accepted_comments, 2);
    assert_eq!(finished.duplicate_events, 1);
    assert_eq!(finished.pages_read, 2);
    // Two `liveChatMessages.list` calls at five units each, against the default daily quota.
    assert_eq!(finished.quota_units_estimate, 10);
    assert_eq!(finished.daily_quota_units, 10_000);
    let reported = finished_rx.recv_timeout(Duration::from_secs(2))?;
    assert_eq!(
        reported.phase,
        LivePhase::Ended,
        "on_finish sees the final status"
    );
    assert!(
        finished_rx.try_recv().is_err(),
        "on_finish runs exactly once"
    );
    // The source reported health on the state stream, and the finished reader left it
    // disconnected without an error: the live simply ended.
    let sources = runtime.sources();
    let [youtube] = sources.as_slice() else {
        return Err("expected exactly one reported source".into());
    };
    assert_eq!(youtube.platform, Platform::Youtube);
    assert_eq!(youtube.status, "disconnected");
    assert_eq!(youtube.error_code, None);

    let accepting = controls.status().await?.ok_or("round vanished")?;
    controls.apply(accepting.cursor, Action::Close).await?;
    let scored = timeout(Duration::from_secs(8), async {
        loop {
            let status = controls.status().await?.ok_or("session disappeared")?;
            // Scoring finishes after the round leaves the answer window.
            if status.standings.ranked_participants_count > 0 {
                return Ok::<_, Box<dyn std::error::Error>>(status);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await??;
    assert_eq!(scored.standings.participants_count, 2);
    assert_eq!(scored.standings.ranked_participants_count, 1);
    let [winner] = scored.standings.top.as_slice() else {
        return Err("expected exactly one correct viewer on the leaderboard".into());
    };
    assert_eq!(winner.display_name, "Lan");
    assert_eq!(winner.correct_answers_count, 1);
    runtime.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn the_simulator_profile_never_exposes_the_platform_chat_parts() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    let runtime = StudioRuntime::start_in_mode(
        config(root),
        live_quiz_studio_runtime::StudioMode::Simulator,
    )
    .await?;
    assert!(runtime.youtube_live_parts().is_none());
    runtime.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn a_second_start_is_refused_while_a_chat_is_being_read_and_stop_ends_it()
-> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    support::seeded_database(root)?.select_installed_pack("package-1")?;
    let mut runtime = StudioRuntime::start(config(root)).await?;
    runtime.set_platform_ready(Platform::Youtube, true);
    let parts = runtime.youtube_live_parts().ok_or("missing parts")?;
    let transport = || GatedTransport {
        pages: VecDeque::new(),
        gate: Arc::new(Notify::new()),
        first: true,
    };
    let live = YoutubeLive::default();
    live.start(parts.clone(), live_chat()?, transport(), |_| {})
        .await?;
    let second = live.start(parts, live_chat()?, transport(), |_| {}).await;
    assert_eq!(
        second.err().map(|error| error.code()),
        Some("youtube_live_busy")
    );

    live.stop();
    let stopped = wait_until(&live, |status| status.phase != LivePhase::Running).await?;
    assert_eq!(stopped.phase, LivePhase::Stopped);
    runtime.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn starting_without_a_ready_connector_or_a_pack_is_refused_and_leaves_the_reader_idle()
-> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    support::seeded_database(root)?.select_installed_pack("package-1")?;
    let runtime = StudioRuntime::start(config(root)).await?;
    let parts = runtime.youtube_live_parts().ok_or("missing parts")?;
    let live = YoutubeLive::default();
    let transport = GatedTransport {
        pages: VecDeque::new(),
        gate: Arc::new(Notify::new()),
        first: true,
    };
    let error = live
        .start(parts, live_chat()?, transport, |_| {})
        .await
        .err()
        .ok_or("start must be refused while the connector is not ready")?;
    assert_eq!(error.code(), "youtube_live_preflight_blocked");
    assert_eq!(live.status().phase, LivePhase::Idle);
    runtime.shutdown().await?;
    Ok(())
}

fn chat_for(room: &str) -> support::TestResult<live_quiz_connector_youtube::discovery::LiveChat> {
    Ok(Broadcast::new(
        format!("broadcast-{room}"),
        "Buổi live",
        Some(room.to_owned()),
        LifeCycle::Live,
    )
    .live_chat()?)
}

fn one_page_transport(pages: Vec<Value>) -> GatedTransport {
    let gate = Arc::new(Notify::new());
    // The gate only matters for the first read; open it so the page is served at once.
    gate.notify_one();
    GatedTransport {
        pages: VecDeque::from(pages),
        gate,
        first: true,
    }
}

#[tokio::test]
async fn an_open_session_that_belongs_to_another_room_stops_the_reader_with_a_clear_reason()
-> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    support::seeded_database(root)?.select_installed_pack("package-1")?;
    let mut runtime = StudioRuntime::start(config(root)).await?;
    runtime.set_platform_ready(Platform::Youtube, true);
    let parts = runtime.youtube_live_parts().ok_or("missing parts")?;

    let live = YoutubeLive::default();
    // The first broadcast binds the session to its room.
    let first_page = page(
        "t1",
        true,
        vec![message_in("chat-a", "LCC.a1", "UC-lan", "Lan", "hello")],
    );
    live.start(
        parts.clone(),
        chat_for("chat-a")?,
        one_page_transport(vec![first_page]),
        |_| {},
    )
    .await?;
    wait_until(&live, |status| status.phase == LivePhase::Ended).await?;

    // Reading another broadcast into the same open session can never work.
    let second_page = page(
        "t1",
        true,
        vec![message_in("chat-b", "LCC.b1", "UC-lan", "Lan", "hello")],
    );
    live.start(
        parts,
        chat_for("chat-b")?,
        one_page_transport(vec![second_page]),
        |_| {},
    )
    .await?;
    let failed = wait_until(&live, |status| status.phase != LivePhase::Running).await?;
    assert_eq!(failed.phase, LivePhase::Failed, "{failed:?}");
    assert_eq!(failed.error_code, Some("session_source_conflict"));
    // The state stream already says why the source is down by the time a new Start is admitted.
    let sources = runtime.sources();
    let [youtube] = sources.as_slice() else {
        return Err("expected exactly one reported source".into());
    };
    assert_eq!(youtube.status, "disconnected");
    assert_eq!(
        youtube.error_code.as_deref(),
        Some("session_source_conflict")
    );
    runtime.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn comments_from_another_room_are_ignored_and_stop_and_wait_ends_the_reader()
-> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    support::seeded_database(root)?.select_installed_pack("package-1")?;
    let mut runtime = StudioRuntime::start(config(root)).await?;
    runtime.set_platform_ready(Platform::Youtube, true);
    let parts = runtime.youtube_live_parts().ok_or("missing parts")?;

    let live = YoutubeLive::default();
    let page = page(
        "t1",
        false,
        vec![message_in(
            "another-room",
            "LCC.x",
            "UC-lan",
            "Lan",
            "hello",
        )],
    );
    live.start(parts, live_chat()?, one_page_transport(vec![page]), |_| {})
        .await?;
    let seen = wait_until(&live, |status| status.pages_read >= 1).await?;
    assert_eq!(seen.accepted_comments, 0);
    assert_eq!(seen.rejected_events, 1, "not this game's chat");

    live.stop_and_wait(Duration::from_secs(5)).await;
    assert_eq!(live.status().phase, LivePhase::Stopped);
    runtime.shutdown().await?;
    Ok(())
}
