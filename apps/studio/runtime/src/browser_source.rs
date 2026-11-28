//! OBS setup uses one stable overlay grant for the current Studio process.

use crate::{OverlayClientId, RuntimeError, StudioRuntime, at};
use std::fmt;

const OBS_BROWSER_CLIENT: &str = "obs-main";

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
    /// Repeated copies preserve the active grant and do not disconnect an existing OBS source.
    pub fn browser_source_url(&mut self) -> Result<&BrowserSourceUrl, RuntimeError> {
        match &mut self.obs_browser_source {
            Some(url) => Ok(url),
            slot => {
                let client = OverlayClientId::new(OBS_BROWSER_CLIENT)
                    .map_err(at("construct OBS Browser Source client ID"))?;
                let token = self
                    .auth
                    .issue_overlay(client)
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
