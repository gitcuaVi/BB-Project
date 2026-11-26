//! 10.04b: a stalled provider across sessions cannot block commands or build unbounded jobs.
mod support;
use live_quiz_voice_runtime::{Announcement, SpeechSynthesizer, SynthesisError};
use serde_json::json;
use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc::SyncSender};
use std::time::Duration;
use support::*;

type ReleaseGate = Arc<(Mutex<bool>, Condvar)>;
struct StalledProvider {
    entered: SyncSender<()>,
    release: ReleaseGate,
}
impl SpeechSynthesizer for StalledProvider {
    fn synthesize(&self, _: &Announcement) -> Result<Vec<i16>, SynthesisError> {
        let _ = self.entered.try_send(());
        let (released, wake) = &*self.release;
        let released = released.lock().unwrap_or_else(PoisonError::into_inner);
        let _released = wake
            .wait_while(released, |released| !*released)
            .unwrap_or_else(PoisonError::into_inner);
        Ok(vec![1; 240])
    }
    fn is_ai_voice(&self) -> bool {
        true
    }
}

struct ReleaseOnDrop(ReleaseGate);
impl Drop for ReleaseOnDrop {
    fn drop(&mut self) {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.0.1.notify_all();
    }
}

#[tokio::test]
async fn full_provider_backlog_finishes_announcing_and_keeps_commands_responsive() -> TestResult {
    let directory = tempfile::tempdir()?;
    let release = Arc::new((Mutex::new(false), Condvar::new()));
    let release_on_drop = ReleaseOnDrop(release.clone());
    let (entered, started) = std::sync::mpsc::sync_channel(1);
    let harness = Harness::start_with_voice(
        directory.path(),
        Arc::new(StalledProvider { entered, release }),
    )
    .await?;
    // One active synthesis + eight buffered requests. Each previous session is finished
    // while its retired request remains behind the stalled provider.
    for index in 0..=9 {
        let session = format!("session-{index}");
        let round = format!("round-{index}");
        let response = harness.command(start_session(&session)).await?;
        assert_eq!(response["outcome"], "accepted", "{response}");
        let response = harness
            .command(command(&round, "prepare_round", Some(&session), json!({})))
            .await?;
        assert_eq!(response["outcome"], "accepted", "{response}");
        let target = json!({"round_id": round});
        let response = harness
            .command(command(
                &format!("start-{index}"),
                "start_round",
                Some(&session),
                target.clone(),
            ))
            .await?;
        assert_eq!(response["outcome"], "accepted", "{response}");
        harness.clock.advance(3_100);
        harness
            .until_accepted(&format!("close-{index}"), |id| {
                command(id, "close_round", Some(&session), target.clone())
            })
            .await?;
        if index == 0 {
            started.recv_timeout(Duration::from_secs(2))?;
        }
        if index < 9 {
            harness
                .until_accepted(&format!("cancel-{index}"), |id| {
                    command(id, "cancel_voice", Some(&session), target.clone())
                })
                .await?;
        }
        // No voice timeout advance: the last round must finish through backpressure failure.
        harness
            .until_accepted(&format!("complete-{index}"), |id| {
                command(id, "complete_session", Some(&session), json!({}))
            })
            .await?;
    }
    drop(release_on_drop);
    harness.shutdown().await?;
    Ok(())
}
