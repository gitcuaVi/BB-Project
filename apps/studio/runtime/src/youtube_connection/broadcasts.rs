//! Listing and picking the live broadcast whose chat Studio will read (09.02).

use super::{
    BrowserLauncher, DiscoveryGateway, OAuthGateway, REFRESH_TOKEN, YoutubeConnection,
    YoutubeError, YoutubeStatus,
};
use crate::secret::{SecretStore, SecretValue};
use live_quiz_connector_youtube::discovery::Broadcast;
use live_quiz_connector_youtube::oauth::RefreshToken;
use serde::Serialize;

/// One active broadcast as the window sees it. It never carries the live chat ID: the window
/// names a broadcast and Studio looks the chat up again before trusting it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BroadcastChoice {
    pub broadcast_id: String,
    pub title: String,
    /// `None` when this broadcast can be picked; otherwise the error code that says why not.
    pub unavailable_reason: Option<&'static str>,
}

impl From<&Broadcast> for BroadcastChoice {
    fn from(broadcast: &Broadcast) -> Self {
        Self {
            broadcast_id: broadcast.broadcast_id().to_owned(),
            title: broadcast.title().to_owned(),
            unavailable_reason: broadcast.live_chat().err().map(|error| error.code()),
        }
    }
}

impl<S, B, O, D> YoutubeConnection<S, B, O, D>
where
    S: SecretStore + 'static,
    B: BrowserLauncher,
    O: OAuthGateway,
    D: DiscoveryGateway,
{
    /// The channel's active broadcasts, each marked with whether its chat can be read.
    pub async fn list_broadcasts(&self) -> Result<Vec<BroadcastChoice>, YoutubeError> {
        let broadcasts = self.fetch_active_broadcasts().await?;
        Ok(broadcasts.iter().map(BroadcastChoice::from).collect())
    }

    /// Picks a broadcast by ID. The broadcasts are read again first: the window is not trusted
    /// to say which chat ID belongs to a broadcast, or whether it is still live.
    pub async fn select_broadcast(
        &self,
        broadcast_id: &str,
    ) -> Result<YoutubeStatus, YoutubeError> {
        let broadcasts = self.fetch_active_broadcasts().await?;
        let broadcast = broadcasts
            .iter()
            .find(|broadcast| broadcast.broadcast_id() == broadcast_id)
            .ok_or(YoutubeError::BroadcastUnavailable)?;
        let chat = broadcast.live_chat().map_err(YoutubeError::Discovery)?;
        self.gate.select(Some(chat));
        self.status().await
    }

    async fn fetch_active_broadcasts(&self) -> Result<Vec<Broadcast>, YoutubeError> {
        let oauth = self.ready_oauth()?;
        let _permit = self.gate.acquire()?;
        let stored = self
            .vault(|secrets| secrets.read(REFRESH_TOKEN))
            .await?
            .ok_or(YoutubeError::NotConnected)?;
        let refresh_token =
            RefreshToken::from_vault(stored.expose().to_owned()).map_err(YoutubeError::Oauth)?;
        let access = oauth
            .refresh(&refresh_token)
            .await
            .map_err(YoutubeError::Oauth)?;
        if let Some(rotated) = access.rotated_refresh_token {
            let value = SecretValue::parse(REFRESH_TOKEN, rotated.expose())
                .map_err(YoutubeError::Secret)?;
            self.vault(move |secrets| secrets.put(REFRESH_TOKEN, &value))
                .await?;
        }
        self.discovery
            .list_active(&access.access_token)
            .await
            .map_err(YoutubeError::Discovery)
    }
}
