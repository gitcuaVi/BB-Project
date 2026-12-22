use serde::Serialize;

/// Result of a prerequisite or diagnostic check before starting a live session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Passed,
    Warning,
    Blocker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceAvailability {
    Primary,
    FallbackOnly,
    Unavailable,
}

impl VoiceAvailability {
    pub fn status(self) -> CheckStatus {
        match self {
            Self::Primary => CheckStatus::Passed,
            Self::FallbackOnly => CheckStatus::Warning,
            Self::Unavailable => CheckStatus::Blocker,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PreflightReport {
    pub connector: CheckStatus,
    pub game_pack: CheckStatus,
    pub voice: VoiceAvailability,
    pub obs_playback: CheckStatus,
}

impl PreflightReport {
    pub fn evaluate(
        is_connector_connected: bool,
        is_game_pack_available: bool,
        voice: VoiceAvailability,
        is_obs_playback_verified: bool,
    ) -> Self {
        let required = |is_ready| {
            if is_ready {
                CheckStatus::Passed
            } else {
                CheckStatus::Blocker
            }
        };
        Self {
            connector: required(is_connector_connected),
            game_pack: required(is_game_pack_available),
            voice,
            obs_playback: if is_obs_playback_verified {
                CheckStatus::Passed
            } else {
                CheckStatus::Warning
            },
        }
    }

    pub fn can_start(self) -> bool {
        ![
            self.connector,
            self.game_pack,
            self.voice.status(),
            self.obs_playback,
        ]
        .contains(&CheckStatus::Blocker)
    }
}

#[cfg(test)]
mod tests {
    use super::{CheckStatus, PreflightReport, VoiceAvailability};

    #[test]
    fn either_missing_prerequisite_blocks_start() {
        for (connector, game_pack) in [(false, false), (false, true), (true, false)] {
            let report =
                PreflightReport::evaluate(connector, game_pack, VoiceAvailability::Primary, true);
            assert!(!report.can_start());
            assert_eq!(report.connector == CheckStatus::Blocker, !connector);
            assert_eq!(report.game_pack == CheckStatus::Blocker, !game_pack);
        }
    }

    #[test]
    fn fallback_and_unverified_obs_warn_without_blocking() {
        let report = PreflightReport::evaluate(true, true, VoiceAvailability::FallbackOnly, false);
        assert_eq!(report.voice.status(), CheckStatus::Warning);
        assert_eq!(report.obs_playback, CheckStatus::Warning);
        assert!(report.can_start());
    }

    #[test]
    fn unavailable_voice_blocks_and_primary_passes() {
        let report = PreflightReport::evaluate(true, true, VoiceAvailability::Unavailable, true);
        assert_eq!(report.voice.status(), CheckStatus::Blocker);
        assert!(!report.can_start());
        let report = PreflightReport::evaluate(true, true, VoiceAvailability::Primary, true);
        assert_eq!(report.voice.status(), CheckStatus::Passed);
        assert_eq!(report.obs_playback, CheckStatus::Passed);
        assert!(report.can_start());
    }
}
