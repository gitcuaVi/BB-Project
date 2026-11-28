//! OBS setup uses one stable overlay grant for the current Studio process.

use crate::{OverlayClientId, OverlayConnectionMonitor, RuntimeError, StudioRuntime, at};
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
}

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
    /// Address for a temporary OBS source with a test pattern and tone.
    pub fn obs_diagnostics_url(&self) -> String {
        format!("http://{}/overlay/obs-diagnostics.html", self.address)
    }

    pub fn browser_source_status(&self) -> BrowserSourceStatus {
        if self.obs_browser_source.is_none() {
            BrowserSourceStatus::AwaitingUrl
        } else if self.obs_browser_monitor.is_connected() {
            BrowserSourceStatus::Connected
        } else {
            BrowserSourceStatus::AwaitingConnection
        }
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
