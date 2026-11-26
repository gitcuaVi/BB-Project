use live_quiz_domain::{Count, RoundCounts, RoundResult};
use live_quiz_voice_runtime::{
    Announcement, BreakerPolicy, ClipLibrary, FallbackSynthesizer, SpeechSynthesizer,
    SynthesisError, announce,
};
use std::sync::{
    Arc, Condvar, Mutex, PoisonError,
    atomic::{AtomicUsize, Ordering},
    mpsc::{SyncSender, sync_channel},
};
use std::time::Duration;

struct StalledProvider {
    calls: AtomicUsize,
    released: Mutex<bool>,
    release: Condvar,
    entered: SyncSender<()>,
}

impl SpeechSynthesizer for StalledProvider {
    fn synthesize(&self, _: &Announcement) -> Result<Vec<i16>, SynthesisError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let _ = self.entered.try_send(());
        let released = self.released.lock().unwrap_or_else(PoisonError::into_inner);
        let _released = self
            .release
            .wait_while(released, |released| !*released)
            .unwrap_or_else(PoisonError::into_inner);
        Ok(vec![1; 240])
    }

    fn is_ai_voice(&self) -> bool {
        true
    }
}

#[test]
fn manual_resets_cannot_accumulate_provider_threads_after_a_timeout()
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
    let (entered, started) = sync_channel(4);
    let provider = Arc::new(StalledProvider {
        calls: AtomicUsize::new(0),
        released: Mutex::new(false),
        release: Condvar::new(),
        entered,
    });
    let fallback = FallbackSynthesizer::new(
        Some(provider.clone()),
        ClipLibrary::chimes(),
        BreakerPolicy {
            job_budget: Duration::from_millis(50),
            ..BreakerPolicy::default()
        },
        Arc::new(|| 0),
    );
    fallback.synthesize(&announcement)?;
    started.recv_timeout(Duration::from_secs(1))?;
    for _ in 0..3 {
        fallback.reset();
        fallback.synthesize(&announcement)?;
    }
    let calls_while_stalled = provider.calls.load(Ordering::SeqCst);
    *provider
        .released
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = true;
    provider.release.notify_all();
    assert_eq!(
        calls_while_stalled, 1,
        "timed-out primary must retain its concurrency slot"
    );
    assert_eq!(fallback.health().fallback_jobs_total, 4);
    // When the stalled call finally exits, its slot is reusable without recreating runtime.
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        fallback.reset();
        if fallback.synthesize(&announcement)? == vec![1; 240] {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "primary slot was not released"
        );
        std::thread::yield_now();
    }
    Ok(())
}
