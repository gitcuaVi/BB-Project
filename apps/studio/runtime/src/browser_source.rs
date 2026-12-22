//! OBS setup uses one stable overlay grant for the current Studio process.

use crate::{
    OverlayClientId, OverlayConnectionMonitor, RuntimeError, StudioRuntime, at,
    preflight::CheckStatus,
};
use serde::Serialize;
use std::fmt;

const OBS_BROWSER_CLIENT: &str = "obs-main";

pub(crate) fn monitor() -> Result<OverlayConnectionMonitor, RuntimeError> {
    OverlayClientId::new(OBS_BROWSER_CLIENT)
        .map(OverlayConnectionMonitor::new)
        .map_err(at("construct OBS Browser Source client ID"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserSourceStatus {
    AwaitingUrl,
    AwaitingConnection,
    Connected,
    PlaybackConfirmed,
}

/// Whether the OBS Browser Source is on air, checked continuously rather than on demand (11.04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserSourceLink {
    /// No URL has been handed to OBS in this Studio run.
    AwaitingUrl,
    /// A URL exists but OBS has never connected with it.
    NeverConnected,
    Connected,
    /// OBS was connected and is not any more: the source was hidden, removed, reloaded with a
    /// wrong URL, or OBS closed.
    Offline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BrowserSourceHealth {
    pub link: BrowserSourceLink,
    /// Times the source came back after a drop or reload in this Studio run.
    pub reconnects: u64,
    /// How long it has been offline, while `link` is `offline`.
    pub offline_for_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObsPlaybackCheckError {
    BrowserSourceNotConnected,
}

impl fmt::Display for ObsPlaybackCheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the OBS Browser Source is not connected")
    }
}

impl std::error::Error for ObsPlaybackCheckError {}

pub struct BrowserSourceUrl(String);

impl BrowserSourceUrl {
    /// Give this URL to the operator for the OBS Browser Source URL field.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for BrowserSourceUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BrowserSourceUrl(<redacted>)")
    }
}

impl StudioRuntime {
    /// Preview uses the same stage bundle with a credential scoped to state sync.
    pub fn overlay_preview_url(&mut self) -> Result<&BrowserSourceUrl, RuntimeError> {
        match &mut self.overlay_preview {
            Some(url) => Ok(url),
            slot => {
                let token = self
                    .auth
                    .issue_overlay_preview()
                    .map_err(at("issue overlay preview credential"))?;
                Ok(slot.insert(BrowserSourceUrl(format!(
                    "http://{}/overlay/#preview={}",
                    self.address,
                    token.expose()
                ))))
            }
        }
    }

    /// Address for a temporary OBS source with a test pattern and tone.
    pub fn obs_diagnostics_url(&self) -> String {
        format!("http://{}/overlay/obs-diagnostics.html", self.address)
    }

    pub fn browser_source_status(&self) -> BrowserSourceStatus {
        if self.obs_browser_source.is_none() {
            return BrowserSourceStatus::AwaitingUrl;
        }
        match self.obs_browser_monitor.active_generation() {
            Some(generation) if self.obs_playback_confirmation == Some(generation) => {
                BrowserSourceStatus::PlaybackConfirmed
            }
            Some(_) => BrowserSourceStatus::Connected,
            None => BrowserSourceStatus::AwaitingConnection,
        }
    }

    /// Continuous view of the OBS Browser Source: on air, never connected, or dropped (and for how
    /// long), plus how often it came back. Uses the monotonic clock of the socket monitor.
    pub fn browser_source_health(&self) -> BrowserSourceHealth {
        let report = self.obs_browser_monitor.report();
        let link = match (self.obs_browser_source.is_some(), report.is_connected) {
            (false, _) => BrowserSourceLink::AwaitingUrl,
            (true, true) => BrowserSourceLink::Connected,
            (true, false) if report.connections_started == 0 => BrowserSourceLink::NeverConnected,
            (true, false) => BrowserSourceLink::Offline,
        };
        BrowserSourceHealth {
            link,
            reconnects: report.connections_started.saturating_sub(1),
            offline_for_ms: (link == BrowserSourceLink::Offline)
                .then_some(report.offline_for)
                .flatten()
                .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)),
        }
    }

    /// Records the operator's confirmation for the current set of live OBS sockets.
    pub fn set_obs_playback_confirmation(
        &mut self,
        confirmed: bool,
    ) -> Result<(), ObsPlaybackCheckError> {
        self.obs_playback_confirmation = if confirmed {
            let generation = self
                .obs_browser_monitor
                .active_generation()
                .filter(|_| self.obs_browser_source.is_some())
                .ok_or(ObsPlaybackCheckError::BrowserSourceNotConnected)?;
            Some(generation)
        } else {
            None
        };
        let mut report = self.preflight;
        report.obs_playback = CheckStatus::Warning;
        self.update_preflight(report);
        Ok(())
    }

    /// Repeated copies preserve the active grant and do not disconnect an existing OBS source.
    pub fn browser_source_url(&mut self) -> Result<&BrowserSourceUrl, RuntimeError> {
        match &mut self.obs_browser_source {
            Some(url) => Ok(url),
            slot => {
                let token = self
                    .auth
                    .issue_overlay(self.obs_browser_monitor.client().clone())
                    .map_err(at("issue OBS Browser Source credential"))?;
                Ok(slot.insert(BrowserSourceUrl(format!(
                    "http://{}/overlay/?token={}&client={OBS_BROWSER_CLIENT}",
                    self.address,
                    token.expose()
                ))))
            }
        }
    }
}
