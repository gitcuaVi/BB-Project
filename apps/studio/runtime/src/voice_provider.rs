//! Chooses the primary speech provider for round announcements.
//!
//! Spoken winners need an OS voice that can read Vietnamese. When none is installed (or probing
//! fails) the runtime keeps playing the recorded clips, so a round never waits on speech.
use crate::preflight::VoiceAvailability;
use live_quiz_voice_runtime::{
    BreakerPolicy, ClipLibrary, FallbackSynthesizer, SpeechSynthesizer, WindowsTts,
};
use std::sync::Arc;
use std::time::Duration;

/// How long listing installed voices may take. PowerShell cold start is the dominant cost.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// Per-announcement synthesis budget; below `BreakerPolicy::job_budget` so the child is reaped
/// before the fallback gives up on the job.
const SYNTHESIS_TIMEOUT: Duration = Duration::from_secs(4);

/// Which OS voice to use. `Automatic` requires an installed `vi-VN` voice; `Named` is an explicit
/// opt-in by the operator and must still be installed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum VoiceSelection {
    #[default]
    Automatic,
    Named(String),
    /// Recorded clips only; nothing is probed or spawned.
    ClipsOnly,
}

impl VoiceSelection {
    /// Reads the operator override. Empty or `off` means clips only.
    pub fn from_setting(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            None | Some("") => Self::Automatic,
            Some(name) if name.eq_ignore_ascii_case("off") => Self::ClipsOnly,
            Some(name) => Self::Named(name.to_owned()),
        }
    }
}

pub(crate) struct ComposedVoice {
    pub synthesizer: FallbackSynthesizer,
    pub availability: VoiceAvailability,
}

pub(crate) fn compose(
    selection: &VoiceSelection,
    now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
) -> ComposedVoice {
    let primary = match selection {
        VoiceSelection::ClipsOnly => None,
        VoiceSelection::Automatic => detect(None),
        VoiceSelection::Named(name) => detect(Some(name)),
    };
    build(
        primary.map(|tts| Arc::new(tts) as Arc<dyn SpeechSynthesizer>),
        now_ms,
    )
}

fn detect(preferred: Option<&str>) -> Option<WindowsTts> {
    // A failed probe is not fatal: the fallback clips keep every round completable.
    WindowsTts::detect(SYNTHESIS_TIMEOUT, PROBE_TIMEOUT, preferred)
        .ok()
        .flatten()
}

pub(crate) fn build(
    primary: Option<Arc<dyn SpeechSynthesizer>>,
    now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
) -> ComposedVoice {
    let availability = if primary.is_some() {
        VoiceAvailability::Primary
    } else {
        VoiceAvailability::FallbackOnly
    };
    ComposedVoice {
        synthesizer: FallbackSynthesizer::new(
            primary,
            ClipLibrary::chimes(),
            BreakerPolicy::default(),
            now_ms,
        ),
        availability,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use live_quiz_domain::{Count, RoundCounts, RoundResult};
    #[cfg(windows)]
    use live_quiz_domain::{
        DisplayName, DurationMs, Participant, ParticipantKey, Platform, RoundWinner, Score, UserId,
    };
    use live_quiz_voice_runtime::{Announcement, AnnouncementKind, SynthesisError, announce};

    struct FixedVoice;
    impl SpeechSynthesizer for FixedVoice {
        fn synthesize(&self, _: &Announcement) -> Result<Vec<i16>, SynthesisError> {
            Ok(vec![7; 480])
        }
        fn is_ai_voice(&self) -> bool {
            true
        }
    }

    fn no_winner() -> Result<Announcement, Box<dyn std::error::Error>> {
        Ok(announce(&RoundResult::new(
            "LIGHTER".into(),
            None,
            None,
            RoundCounts {
                correct_users_count: Count::new(0)?,
                unique_participants_count: Count::new(0)?,
                accepted_comment_count: Count::new(0)?,
            },
        )?))
    }

    #[test]
    fn setting_maps_to_selection() {
        assert_eq!(
            VoiceSelection::from_setting(None),
            VoiceSelection::Automatic
        );
        assert_eq!(
            VoiceSelection::from_setting(Some("  ")),
            VoiceSelection::Automatic
        );
        assert_eq!(
            VoiceSelection::from_setting(Some("OFF")),
            VoiceSelection::ClipsOnly
        );
        assert_eq!(
            VoiceSelection::from_setting(Some(" Microsoft Zira ")),
            VoiceSelection::Named("Microsoft Zira".into())
        );
    }

    #[test]
    fn clips_only_never_reports_a_primary_voice() {
        let composed = compose(&VoiceSelection::ClipsOnly, Arc::new(|| 0));
        assert_eq!(composed.availability, VoiceAvailability::FallbackOnly);
    }

    #[test]
    fn a_missing_named_voice_degrades_to_clips() {
        let composed = compose(
            &VoiceSelection::Named("LQS voice that is not installed".into()),
            Arc::new(|| 0),
        );
        assert_eq!(composed.availability, VoiceAvailability::FallbackOnly);
    }

    /// Real OS voice through the same composition Studio uses. Any installed voice stands in
    /// for vi-VN so the path is covered on machines without a Vietnamese voice.
    #[cfg(windows)]
    #[test]
    fn an_installed_named_voice_reads_the_winner_instead_of_the_clip()
    -> Result<(), Box<dyn std::error::Error>> {
        let Some(installed) = WindowsTts::installed_voices(Duration::from_secs(20))?
            .into_iter()
            .next()
        else {
            return Ok(());
        };
        let winner = RoundWinner::new(
            Participant::new(
                ParticipantKey {
                    platform: Platform::Youtube,
                    user_id: UserId::new("user-1")?,
                },
                DisplayName::new("Minh An")?,
                None,
            ),
            DurationMs::new(1_200)?,
            Score::new(100)?,
        )?;
        let announcement = announce(&RoundResult::new(
            "LIGHTER".into(),
            None,
            Some(winner),
            RoundCounts {
                correct_users_count: Count::new(1)?,
                unique_participants_count: Count::new(1)?,
                accepted_comment_count: Count::new(1)?,
            },
        )?);
        let composed = compose(&VoiceSelection::Named(installed.name), Arc::new(|| 0));
        assert_eq!(composed.availability, VoiceAvailability::Primary);
        let samples = composed.synthesizer.synthesize(&announcement)?;
        assert_ne!(
            samples,
            ClipLibrary::chimes().clip(AnnouncementKind::Winner)
        );
        assert_eq!(composed.synthesizer.health().fallback_jobs_total, 0);
        // A spoken sentence is much longer than the 440 ms chime.
        assert!(samples.len() > 24_000);
        Ok(())
    }

    #[test]
    fn a_primary_voice_is_used_and_clips_remain_the_safety_net()
    -> Result<(), Box<dyn std::error::Error>> {
        let announcement = no_winner()?;
        let spoken = build(Some(Arc::new(FixedVoice)), Arc::new(|| 0));
        assert_eq!(spoken.availability, VoiceAvailability::Primary);
        assert_eq!(spoken.synthesizer.synthesize(&announcement)?, vec![7; 480]);

        let clips = build(None, Arc::new(|| 0));
        assert_eq!(
            clips.synthesizer.synthesize(&announcement)?,
            ClipLibrary::chimes().clip(AnnouncementKind::NoWinner)
        );
        Ok(())
    }
}
