//! Which live platforms can feed the next session (08.05, [ADR 0055]).
//!
//! The preflight used to carry one flag for "the connector". With several platforms in one
//! session each platform reports for itself, and a session may start as soon as at least one
//! enabled platform is ready: a platform that is still being connected must not block the others.
//! Platforms that have no connector yet (Facebook, TikTok) are not listed, so nothing claims they
//! are ready or missing.
//!
//! [ADR 0055]: ../../../docs/decisions/0055-multi-platform-sessions.md

pub use live_quiz_domain::Platform;
use std::collections::BTreeSet;

/// Platforms Studio can read live chat from, in the order they are shown.
pub const LIVE_PLATFORMS: [Platform; 1] = [Platform::Youtube];

/// Name shown to the person running the live. `None` for platforms Studio never presents as a
/// live source (the Simulator has its own profile).
pub fn platform_label(platform: Platform) -> Option<&'static str> {
    match platform {
        Platform::Youtube => Some("YouTube"),
        Platform::Tiktok => Some("TikTok"),
        Platform::Simulator => None,
    }
}

/// The set of platforms whose connector is ready. Immutable: changes return a new value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlatformReadiness {
    ready: BTreeSet<Platform>,
}

impl PlatformReadiness {
    #[must_use]
    pub fn with(&self, platform: Platform, is_ready: bool) -> Self {
        let mut ready = self.ready.clone();
        if is_ready {
            ready.insert(platform);
        } else {
            ready.remove(&platform);
        }
        Self { ready }
    }

    pub fn is_ready(&self, platform: Platform) -> bool {
        self.ready.contains(&platform)
    }

    pub fn any_ready(&self) -> bool {
        !self.ready.is_empty()
    }

    /// Ready state of every platform Studio can read, in display order.
    pub fn listed(&self) -> Vec<(Platform, bool)> {
        LIVE_PLATFORMS
            .iter()
            .map(|platform| (*platform, self.is_ready(*platform)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{LIVE_PLATFORMS, PlatformReadiness, platform_label};
    use live_quiz_domain::Platform;

    #[test]
    fn nothing_is_ready_until_a_platform_reports() {
        let readiness = PlatformReadiness::default();
        assert!(!readiness.any_ready());
        assert_eq!(readiness.listed(), vec![(Platform::Youtube, false)]);
    }

    #[test]
    fn one_ready_platform_is_enough_and_the_others_stay_independent() {
        let both = PlatformReadiness::default()
            .with(Platform::Youtube, true)
            .with(Platform::Tiktok, true);
        let after_tiktok_drops = both.with(Platform::Tiktok, false);
        assert!(after_tiktok_drops.any_ready());
        assert!(after_tiktok_drops.is_ready(Platform::Youtube));
        assert!(!after_tiktok_drops.is_ready(Platform::Tiktok));
        assert!(
            !after_tiktok_drops
                .with(Platform::Youtube, false)
                .any_ready()
        );
    }

    #[test]
    fn changing_a_copy_leaves_the_original_untouched() {
        let original = PlatformReadiness::default();
        let changed = original.with(Platform::Youtube, true);
        assert!(!original.any_ready());
        assert!(changed.any_ready());
        assert_eq!(changed.with(Platform::Youtube, true), changed);
    }

    #[test]
    fn every_listed_platform_has_a_label() {
        assert!(
            LIVE_PLATFORMS
                .iter()
                .all(|platform| platform_label(*platform).is_some())
        );
        assert_eq!(platform_label(Platform::Simulator), None);
    }
}
