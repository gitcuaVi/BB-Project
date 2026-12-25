//! Connect and disconnect a YouTube channel (09.01b, ADR 0054).
//!
//! The connector crate owns the OAuth protocol. This module owns what happens around it inside
//! Studio: opening the system browser, listening on loopback for the redirect, and keeping the
//! refresh token in the credential vault. No token ever reaches the WebView.

mod answer_page;
mod broadcasts;
mod loopback;
#[cfg(test)]
mod tests;

pub use broadcasts::BroadcastChoice;

use crate::{
    StudioMode,
    secret::{SecretError, SecretKind, SecretStore, SecretValue},
};
pub use live_quiz_connector_youtube::discovery::LiveDiscoveryClient;
use live_quiz_connector_youtube::discovery::{Broadcast, DiscoveryError, LiveChat};
pub use live_quiz_connector_youtube::oauth::OAuthClient;
use live_quiz_connector_youtube::oauth::{
    AccessToken, AuthorizationCode, ClientConfig, OAuthError, PendingAuthorization, RefreshToken,
};
use reqwest::Url;
use serde::Serialize;
use std::{
    future::Future,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::watch;

/// How long the person has to finish the Google consent screen.
pub const AUTHORIZATION_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const REFRESH_TOKEN: SecretKind = SecretKind::YoutubeRefreshToken;
const CONSENT_HOST: &str = "accounts.google.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YoutubeError {
    /// No OAuth client ID was built into or provided to this Studio.
    NotConfigured,
    /// The Simulator profile never talks to a real platform.
    SimulatorProfile,
    /// A sign-in or disconnect is already running.
    Busy,
    Browser,
    Listener,
    TimedOut,
    Cancelled,
    /// There is no refresh token: connect a channel first.
    NotConnected,
    /// The broadcast the person picked is no longer among the active broadcasts.
    BroadcastUnavailable,
    Oauth(OAuthError),
    Discovery(DiscoveryError),
    Secret(SecretError),
}

impl YoutubeError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotConfigured => "youtube_not_configured",
            Self::SimulatorProfile => "youtube_simulator_profile",
            Self::Busy => "youtube_connect_busy",
            Self::Browser => "youtube_browser_unavailable",
            Self::Listener => "youtube_listener_unavailable",
            Self::TimedOut => "youtube_connect_timed_out",
            Self::Cancelled => "youtube_connect_cancelled",
            Self::NotConnected => "youtube_not_connected",
            Self::BroadcastUnavailable => "youtube_broadcast_unavailable",
            Self::Oauth(error) => error.code(),
            Self::Discovery(error) => error.code(),
            Self::Secret(error) => error.code(),
        }
    }
}

impl std::fmt::Display for YoutubeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for YoutubeError {}

/// Opens a URL in the person's default browser.
pub trait BrowserLauncher: Send + Sync {
    fn open(&self, url: &str) -> Result<(), YoutubeError>;
}

/// The OAuth operations this flow needs. `OAuthClient` is the real implementation; tests use a
/// fake so no request reaches Google.
pub trait OAuthGateway: Send + Sync {
    fn begin(&self, port: u16) -> Result<(Url, PendingAuthorization), OAuthError>;

    /// Returns the long-lived refresh token that the exchange must carry.
    fn exchange(
        &self,
        pending: PendingAuthorization,
        code: AuthorizationCode,
    ) -> impl Future<Output = Result<RefreshToken, OAuthError>> + Send;

    fn revoke(&self, token: &RefreshToken) -> impl Future<Output = Result<(), OAuthError>> + Send;

    /// Trades the refresh token for a short-lived access token.
    fn refresh(
        &self,
        token: &RefreshToken,
    ) -> impl Future<Output = Result<RefreshedAccess, OAuthError>> + Send;
}

/// What a refresh returns. Google sometimes rotates the refresh token; when it does the new one
/// replaces the stored one.
pub struct RefreshedAccess {
    pub access_token: AccessToken,
    /// How long the access token stays valid, counted from when it was received.
    pub expires_in: Duration,
    pub rotated_refresh_token: Option<RefreshToken>,
}

impl std::fmt::Debug for RefreshedAccess {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RefreshedAccess")
            .finish_non_exhaustive()
    }
}

/// Reads the person's active broadcasts. `LiveDiscoveryClient` is the real implementation.
pub trait DiscoveryGateway: Send + Sync {
    fn list_active(
        &self,
        token: &AccessToken,
    ) -> impl Future<Output = Result<Vec<Broadcast>, DiscoveryError>> + Send;
}

impl DiscoveryGateway for LiveDiscoveryClient {
    async fn list_active(&self, token: &AccessToken) -> Result<Vec<Broadcast>, DiscoveryError> {
        Self::list_active(self, token).await
    }
}

impl OAuthGateway for OAuthClient {
    fn begin(&self, port: u16) -> Result<(Url, PendingAuthorization), OAuthError> {
        self.begin_authorization(port)
    }

    async fn exchange(
        &self,
        pending: PendingAuthorization,
        code: AuthorizationCode,
    ) -> Result<RefreshToken, OAuthError> {
        let grant = Self::exchange(self, pending, code).await?;
        grant
            .refresh_token()
            .cloned()
            .ok_or(OAuthError::InvalidResponse)
    }

    async fn revoke(&self, token: &RefreshToken) -> Result<(), OAuthError> {
        Self::revoke(self, token).await
    }

    async fn refresh(&self, token: &RefreshToken) -> Result<RefreshedAccess, OAuthError> {
        let grant = Self::refresh(self, token).await?;
        Ok(RefreshedAccess {
            access_token: grant.access_token().clone(),
            expires_in: grant.expires_in(),
            rotated_refresh_token: grant.refresh_token().cloned(),
        })
    }
}

/// Shared by every command so a second click cannot start a second sign-in, and so the Cancel
/// button can stop the one that is waiting. It also holds the live chat the person picked, which
/// lives only as long as this Studio run.
#[derive(Debug)]
pub struct ConnectionGate {
    is_busy: AtomicBool,
    cancel: watch::Sender<u64>,
    selection: Mutex<Option<LiveChat>>,
}

impl Default for ConnectionGate {
    fn default() -> Self {
        Self {
            is_busy: AtomicBool::new(false),
            cancel: watch::channel(0).0,
            selection: Mutex::new(None),
        }
    }
}

impl ConnectionGate {
    /// The live chat the person picked, already checked to be live. Native code only: the chat
    /// ID is not part of any status sent to the window.
    pub fn selected_live_chat(&self) -> Option<LiveChat> {
        self.selection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn select(&self, chat: Option<LiveChat>) {
        *self
            .selection
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = chat;
    }

    pub fn is_busy(&self) -> bool {
        self.is_busy.load(Ordering::Acquire)
    }

    /// Stops a sign-in that is waiting for the browser. Does nothing when idle, so a stale click
    /// cannot cancel the next sign-in.
    pub fn cancel(&self) {
        if self.is_busy() {
            self.cancel
                .send_modify(|count| *count = count.wrapping_add(1));
        }
    }

    fn acquire(&self) -> Result<Permit<'_>, YoutubeError> {
        self.is_busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| YoutubeError::Busy)?;
        Ok(Permit(self))
    }
}

struct Permit<'a>(&'a ConnectionGate);

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.is_busy.store(false, Ordering::Release);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    Ready,
    NotConfigured,
    SimulatorProfile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct YoutubeStatus {
    pub availability: Availability,
    pub is_connected: bool,
    pub is_connecting: bool,
    /// Title of the broadcast the person picked, if any.
    pub selected_broadcast_title: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Revocation {
    /// Google confirmed the access is gone.
    Revoked,
    /// The token was removed from this computer but Google could not be reached. The person can
    /// remove Studio's access in their Google account.
    NotConfirmed,
    /// There was nothing to revoke.
    NotConnected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DisconnectReport {
    pub status: YoutubeStatus,
    pub revocation: Revocation,
}

pub struct YoutubeConnection<S, B, O, D> {
    secrets: Arc<S>,
    browser: B,
    /// `None` when no client ID is configured.
    oauth: Option<O>,
    discovery: D,
    gate: Arc<ConnectionGate>,
    mode: StudioMode,
    authorization_timeout: Duration,
}

impl<S, B, O, D> std::fmt::Debug for YoutubeConnection<S, B, O, D> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("YoutubeConnection")
            .finish_non_exhaustive()
    }
}

impl<S, B, O, D> YoutubeConnection<S, B, O, D>
where
    S: SecretStore + 'static,
    B: BrowserLauncher,
    O: OAuthGateway,
    D: DiscoveryGateway,
{
    pub fn new(
        secrets: Arc<S>,
        browser: B,
        oauth: Option<O>,
        discovery: D,
        gate: Arc<ConnectionGate>,
        mode: StudioMode,
    ) -> Self {
        Self {
            secrets,
            browser,
            oauth,
            discovery,
            gate,
            mode,
            authorization_timeout: AUTHORIZATION_TIMEOUT,
        }
    }

    #[must_use]
    pub fn with_authorization_timeout(mut self, timeout: Duration) -> Self {
        self.authorization_timeout = timeout;
        self
    }

    pub async fn status(&self) -> Result<YoutubeStatus, YoutubeError> {
        let is_connected = self
            .vault(|secrets| secrets.is_configured(REFRESH_TOKEN))
            .await?;
        Ok(YoutubeStatus {
            availability: self.availability(),
            is_connected,
            is_connecting: self.gate.is_busy(),
            selected_broadcast_title: self
                .gate
                .selected_live_chat()
                .map(|chat| chat.title().to_owned()),
        })
    }

    /// Opens the consent page, waits for the redirect and stores the refresh token. A failed
    /// sign-in leaves any token that was already stored untouched.
    pub async fn connect(&self) -> Result<YoutubeStatus, YoutubeError> {
        self.sign_in().await?;
        // Read after the permit is released, so the status never says "connecting".
        self.status().await
    }

    async fn sign_in(&self) -> Result<(), YoutubeError> {
        let oauth = self.ready_oauth()?;
        let _permit = self.gate.acquire()?;
        let mut cancel = self.gate.cancel.subscribe();
        let (listener, port) = loopback::bind().await?;
        let (url, pending) = oauth.begin(port).map_err(YoutubeError::Oauth)?;
        require_google_consent_page(&url)?;
        self.browser.open(url.as_str())?;
        let code =
            loopback::await_code(&listener, &pending, self.authorization_timeout, &mut cancel)
                .await?;
        drop(listener);
        // Cancel also stops the token exchange, which can take several seconds.
        let token = tokio::select! {
            exchanged = oauth.exchange(pending, code) => exchanged.map_err(YoutubeError::Oauth)?,
            _ = cancel.changed() => return Err(YoutubeError::Cancelled),
        };
        let value =
            SecretValue::parse(REFRESH_TOKEN, token.expose()).map_err(YoutubeError::Secret)?;
        self.vault(move |secrets| secrets.put(REFRESH_TOKEN, &value))
            .await
    }

    /// Removes the token from this computer, and revokes it at Google when it can. The local
    /// token is removed even when Google cannot be reached, so Disconnect always finishes.
    pub async fn disconnect(&self) -> Result<DisconnectReport, YoutubeError> {
        let revocation = self.remove_token().await?;
        Ok(DisconnectReport {
            status: self.status().await?,
            revocation,
        })
    }

    async fn remove_token(&self) -> Result<Revocation, YoutubeError> {
        let _permit = self.gate.acquire()?;
        let revocation = match self.vault(|secrets| secrets.read(REFRESH_TOKEN)).await {
            Ok(None) => Revocation::NotConnected,
            Ok(Some(value)) => self.revoke_remotely(value).await,
            // An unreadable entry (corrupt or foreign) must still be removable, or Disconnect
            // would stay stuck for good. Only an unavailable vault stops here.
            Err(YoutubeError::Secret(SecretError::Invalid)) => Revocation::NotConfirmed,
            Err(error) => return Err(error),
        };
        self.vault(|secrets| secrets.delete(REFRESH_TOKEN)).await?;
        // The picked broadcast belonged to the channel that was just removed.
        self.gate.select(None);
        Ok(revocation)
    }

    async fn revoke_remotely(&self, value: SecretValue) -> Revocation {
        let token = RefreshToken::from_vault(value.expose().to_owned());
        match (&self.oauth, token) {
            (Some(oauth), Ok(token)) if oauth.revoke(&token).await.is_ok() => Revocation::Revoked,
            _ => Revocation::NotConfirmed,
        }
    }

    fn availability(&self) -> Availability {
        if self.mode.is_simulator() {
            Availability::SimulatorProfile
        } else if self.oauth.is_none() {
            Availability::NotConfigured
        } else {
            Availability::Ready
        }
    }

    fn ready_oauth(&self) -> Result<&O, YoutubeError> {
        match (self.availability(), &self.oauth) {
            (Availability::SimulatorProfile, _) => Err(YoutubeError::SimulatorProfile),
            (Availability::Ready, Some(oauth)) => Ok(oauth),
            _ => Err(YoutubeError::NotConfigured),
        }
    }

    /// Runs a blocking Credential Manager call off the async runtime.
    async fn vault<T: Send + 'static>(
        &self,
        work: impl FnOnce(&S) -> Result<T, SecretError> + Send + 'static,
    ) -> Result<T, YoutubeError> {
        let secrets = Arc::clone(&self.secrets);
        tokio::task::spawn_blocking(move || work(&secrets))
            .await
            .map_err(|_| YoutubeError::Secret(SecretError::Unavailable))?
            .map_err(YoutubeError::Secret)
    }
}

/// Builds the Google OAuth client from the configured desktop client ID. `None` when no client
/// ID is configured; an unusable value is an error so a typo is not mistaken for "not set up".
pub fn google_oauth(
    client_id: Option<&str>,
    client_secret: Option<&str>,
) -> Result<Option<OAuthClient>, YoutubeError> {
    let Some(client_id) = client_id.map(str::trim).filter(|id| !id.is_empty()) else {
        return Ok(None);
    };
    let secret = client_secret
        .map(str::trim)
        .filter(|secret| !secret.is_empty());
    let config = ClientConfig::new(client_id, secret).map_err(YoutubeError::Oauth)?;
    OAuthClient::google(config)
        .map(Some)
        .map_err(YoutubeError::Oauth)
}

/// The browser only ever opens Google's consent page, whatever the connector produced.
fn require_google_consent_page(url: &Url) -> Result<(), YoutubeError> {
    let is_google = url.scheme() == "https"
        && url.host_str() == Some(CONSENT_HOST)
        && url.username().is_empty()
        && url.password().is_none();
    if is_google {
        Ok(())
    } else {
        Err(YoutubeError::Browser)
    }
}
