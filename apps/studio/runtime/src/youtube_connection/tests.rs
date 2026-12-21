use super::*;
use live_quiz_connector_youtube::discovery::LifeCycle;
use live_quiz_connector_youtube::oauth::{ClientConfig, begin_authorization};
use std::{collections::HashMap, error::Error, sync::Mutex};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{sleep, timeout},
};

type TestResult = Result<(), Box<dyn Error>>;
const TOKEN: &str = "1//fake-refresh-token_value";
const OLD_TOKEN: &str = "1//old-refresh-token";
const KEY: &str = "youtube_refresh_token";

#[derive(Default)]
struct MemoryVault {
    values: Mutex<HashMap<&'static str, String>>,
    fails_on_put: bool,
}

impl MemoryVault {
    fn holding(token: &str) -> Self {
        let vault = Self::default();
        vault.set(token);
        vault
    }

    fn set(&self, token: &str) {
        if let Ok(mut values) = self.values.lock() {
            values.insert(KEY, token.to_owned());
        }
    }

    fn stored(&self) -> Option<String> {
        self.values.lock().ok()?.get(KEY).cloned()
    }
}

impl SecretStore for MemoryVault {
    fn is_configured(&self, kind: SecretKind) -> Result<bool, SecretError> {
        let values = self.values.lock().map_err(|_| SecretError::Unavailable)?;
        Ok(values.contains_key(kind.storage_name()))
    }

    fn read(&self, kind: SecretKind) -> Result<Option<SecretValue>, SecretError> {
        let values = self.values.lock().map_err(|_| SecretError::Unavailable)?;
        values
            .get(kind.storage_name())
            .map(|stored| SecretValue::parse(kind, stored))
            .transpose()
    }

    fn put(&self, kind: SecretKind, value: &SecretValue) -> Result<(), SecretError> {
        if self.fails_on_put {
            return Err(SecretError::Unavailable);
        }
        let mut values = self.values.lock().map_err(|_| SecretError::Unavailable)?;
        values.insert(kind.storage_name(), value.expose().to_owned());
        Ok(())
    }

    fn delete(&self, kind: SecretKind) -> Result<(), SecretError> {
        let mut values = self.values.lock().map_err(|_| SecretError::Unavailable)?;
        values.remove(kind.storage_name());
        Ok(())
    }
}

const ACCESS: &str = "ya29.fresh-access-token";

struct FakeOAuth {
    exchange: Result<&'static str, OAuthError>,
    revoke: Result<(), OAuthError>,
    /// Access token and an optional rotated refresh token.
    refresh: Result<(&'static str, Option<&'static str>), OAuthError>,
    revoked: Arc<Mutex<Vec<String>>>,
}

impl FakeOAuth {
    fn granting(token: &'static str) -> Self {
        Self {
            exchange: Ok(token),
            revoke: Ok(()),
            refresh: Ok((ACCESS, None)),
            revoked: Arc::default(),
        }
    }
}

/// Answers `list_active` with a fixed result and remembers which access tokens it was given.
struct FakeDiscovery {
    result: Result<Vec<Broadcast>, DiscoveryError>,
    tokens_seen: Arc<Mutex<Vec<String>>>,
}

impl Default for FakeDiscovery {
    fn default() -> Self {
        Self {
            result: Ok(Vec::new()),
            tokens_seen: Arc::default(),
        }
    }
}

impl DiscoveryGateway for FakeDiscovery {
    fn list_active(
        &self,
        token: &AccessToken,
    ) -> impl Future<Output = Result<Vec<Broadcast>, DiscoveryError>> + Send {
        if let Ok(mut seen) = self.tokens_seen.lock() {
            seen.push(token.expose().to_owned());
        }
        let result = self.result.clone();
        async move { result }
    }
}

impl OAuthGateway for FakeOAuth {
    fn begin(&self, port: u16) -> Result<(Url, PendingAuthorization), OAuthError> {
        begin_authorization(&ClientConfig::new("test-client", None)?, port)
    }

    fn exchange(
        &self,
        _pending: PendingAuthorization,
        _code: AuthorizationCode,
    ) -> impl Future<Output = Result<RefreshToken, OAuthError>> + Send {
        let result = self
            .exchange
            .and_then(|token| RefreshToken::from_vault(token.to_owned()));
        async move { result }
    }

    fn revoke(&self, token: &RefreshToken) -> impl Future<Output = Result<(), OAuthError>> + Send {
        if let Ok(mut revoked) = self.revoked.lock() {
            revoked.push(token.expose().to_owned());
        }
        let result = self.revoke;
        async move { result }
    }

    fn refresh(
        &self,
        _token: &RefreshToken,
    ) -> impl Future<Output = Result<RefreshedAccess, OAuthError>> + Send {
        let result = self.refresh.and_then(|(access, rotated)| {
            Ok(RefreshedAccess {
                access_token: AccessToken::parse(access.to_owned())?,
                expires_in: Duration::from_secs(3_599),
                rotated_refresh_token: rotated
                    .map(|token| RefreshToken::from_vault(token.to_owned()))
                    .transpose()?,
            })
        });
        async move { result }
    }
}

#[derive(Clone, Copy)]
enum Step {
    /// Opens connections that never send a request, like a browser preconnect.
    IdleConnections,
    Favicon,
    PostWithValidState,
    WrongState,
    Valid,
    Denied,
}

/// Plays the part of the person's browser: it receives the consent URL and then calls the
/// loopback redirect the way a browser would.
#[derive(Default)]
struct FakeBrowser {
    steps: Vec<Step>,
    opened: Arc<Mutex<Vec<String>>>,
    answers: Arc<Mutex<Vec<String>>>,
}

impl BrowserLauncher for FakeBrowser {
    fn open(&self, url: &str) -> Result<(), YoutubeError> {
        if let Ok(mut opened) = self.opened.lock() {
            opened.push(url.to_owned());
        }
        let consent = Url::parse(url).map_err(|_| YoutubeError::Browser)?;
        let param = |name: &str| {
            consent
                .query_pairs()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
        };
        let (Some(redirect), Some(state)) = (param("redirect_uri"), param("state")) else {
            return Err(YoutubeError::Browser);
        };
        let port = Url::parse(&redirect)
            .ok()
            .and_then(|redirect| redirect.port())
            .ok_or(YoutubeError::Browser)?;
        let (steps, answers) = (self.steps.clone(), Arc::clone(&self.answers));
        tokio::spawn(async move {
            let mut idle = Vec::new();
            for step in steps {
                let (method, target) = match step {
                    Step::IdleConnections => {
                        for _ in 0..5 {
                            if let Ok(stream) = TcpStream::connect(("127.0.0.1", port)).await {
                                idle.push(stream);
                            }
                        }
                        continue;
                    }
                    Step::Favicon => ("GET", "/favicon.ico".to_owned()),
                    Step::PostWithValidState => ("POST", format!("/?state={state}&code=abc")),
                    Step::WrongState => ("GET", "/?state=forged&code=abc".to_owned()),
                    Step::Valid => ("GET", format!("/?state={state}&code=abc")),
                    Step::Denied => ("GET", format!("/?state={state}&error=access_denied")),
                };
                let status = request(port, method, &target).await;
                if let Ok(mut answers) = answers.lock() {
                    answers.push(status);
                }
            }
        });
        Ok(())
    }
}

impl Clone for FakeBrowser {
    fn clone(&self) -> Self {
        Self {
            steps: self.steps.clone(),
            opened: Arc::clone(&self.opened),
            answers: Arc::clone(&self.answers),
        }
    }
}

async fn request(port: u16, method: &str, target: &str) -> String {
    let attempt = async {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.ok()?;
        let message = format!("{method} {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        stream.write_all(message.as_bytes()).await.ok()?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.ok()?;
        reply.lines().next().map(str::to_owned)
    };
    timeout(Duration::from_secs(5), attempt)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "no response".to_owned())
}

type Connection = YoutubeConnection<MemoryVault, FakeBrowser, FakeOAuth, FakeDiscovery>;

fn connection_with(
    vault: MemoryVault,
    browser: FakeBrowser,
    oauth: Option<FakeOAuth>,
    mode: StudioMode,
) -> (Connection, Arc<MemoryVault>) {
    connection_discovering(vault, browser, oauth, FakeDiscovery::default(), mode)
}

fn connection_discovering(
    vault: MemoryVault,
    browser: FakeBrowser,
    oauth: Option<FakeOAuth>,
    discovery: FakeDiscovery,
    mode: StudioMode,
) -> (Connection, Arc<MemoryVault>) {
    let vault = Arc::new(vault);
    let connection = YoutubeConnection::new(
        Arc::clone(&vault),
        browser,
        oauth,
        discovery,
        Arc::default(),
        mode,
    )
    .with_authorization_timeout(Duration::from_secs(10));
    (connection, vault)
}

fn browser_playing(steps: &[Step]) -> FakeBrowser {
    FakeBrowser {
        steps: steps.to_vec(),
        ..FakeBrowser::default()
    }
}

fn listening(browser: FakeBrowser) -> (Connection, Arc<MemoryVault>) {
    connection_with(
        MemoryVault::default(),
        browser,
        Some(FakeOAuth::granting(TOKEN)),
        StudioMode::Live,
    )
}

async fn wait_until_opened(browser: &FakeBrowser) -> TestResult {
    for _ in 0..200 {
        if browser.opened.lock().is_ok_and(|opened| !opened.is_empty()) {
            return Ok(());
        }
        sleep(Duration::from_millis(10)).await;
    }
    Err("the consent page was never opened".into())
}

#[tokio::test]
async fn stores_the_refresh_token_after_ignoring_requests_that_are_not_the_redirect() -> TestResult
{
    let browser = browser_playing(&[
        Step::Favicon,
        Step::PostWithValidState,
        Step::WrongState,
        Step::Valid,
    ]);
    let (connection, vault) = listening(browser.clone());

    let status = connection.connect().await?;

    assert!(status.is_connected && !status.is_connecting);
    assert_eq!(vault.stored().as_deref(), Some(TOKEN));
    let opened = browser.opened.lock().map_err(|_| "poisoned")?.clone();
    assert_eq!(opened.len(), 1);
    let consent = Url::parse(&opened[0])?;
    assert_eq!(consent.host_str(), Some("accounts.google.com"));
    assert!(opened[0].contains("code_challenge_method=S256"));
    assert!(!opened[0].contains(TOKEN));
    // The answers are written after the redirect is accepted; give the task a moment.
    for _ in 0..200 {
        if browser.answers.lock().map_err(|_| "poisoned")?.len() == 4 {
            break;
        }
        sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        *browser.answers.lock().map_err(|_| "poisoned")?,
        [
            "HTTP/1.1 400 Bad Request",
            "HTTP/1.1 405 Method Not Allowed",
            "HTTP/1.1 400 Bad Request",
            "HTTP/1.1 200 OK"
        ]
    );
    Ok(())
}

#[tokio::test]
async fn idle_connections_do_not_delay_the_real_redirect() -> TestResult {
    let (connection, vault) = listening(browser_playing(&[Step::IdleConnections, Step::Valid]));
    let started = std::time::Instant::now();
    assert!(connection.connect().await?.is_connected);
    assert_eq!(vault.stored().as_deref(), Some(TOKEN));
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "idle sockets must not be served one after another"
    );
    Ok(())
}

#[tokio::test]
async fn disconnect_removes_an_entry_that_can_no_longer_be_read() -> TestResult {
    let (connection, vault) = connection_with(
        MemoryVault::holding("not a valid token"),
        FakeBrowser::default(),
        Some(FakeOAuth::granting(TOKEN)),
        StudioMode::Live,
    );
    let report = connection.disconnect().await?;
    assert_eq!(report.revocation, Revocation::NotConfirmed);
    assert_eq!(vault.stored(), None);
    Ok(())
}

#[tokio::test]
async fn a_denied_consent_stores_nothing_and_leaves_an_existing_token_alone() -> TestResult {
    let (connection, vault) = connection_with(
        MemoryVault::holding(OLD_TOKEN),
        browser_playing(&[Step::Denied]),
        Some(FakeOAuth::granting(TOKEN)),
        StudioMode::Live,
    );
    assert_eq!(
        connection.connect().await,
        Err(YoutubeError::Oauth(OAuthError::Denied))
    );
    assert_eq!(vault.stored().as_deref(), Some(OLD_TOKEN));
    assert!(!connection.gate.is_busy());
    Ok(())
}

#[tokio::test]
async fn gives_up_when_the_browser_never_comes_back() -> TestResult {
    let (connection, vault) = listening(FakeBrowser::default());
    let connection = connection.with_authorization_timeout(Duration::from_millis(100));
    assert_eq!(connection.connect().await, Err(YoutubeError::TimedOut));
    assert_eq!(vault.stored(), None);
    assert!(!connection.gate.is_busy());
    assert!(
        connection.connect().await.is_err(),
        "a new sign-in can start"
    );
    Ok(())
}

#[tokio::test]
async fn cancel_stops_a_waiting_sign_in_and_a_second_click_is_refused_meanwhile() -> TestResult {
    let browser = FakeBrowser::default();
    let (connection, vault) = listening(browser.clone());
    let connection = Arc::new(connection);
    let waiting = tokio::spawn({
        let connection = Arc::clone(&connection);
        async move { connection.connect().await }
    });
    wait_until_opened(&browser).await?;

    assert_eq!(connection.connect().await, Err(YoutubeError::Busy));
    assert_eq!(connection.disconnect().await, Err(YoutubeError::Busy));
    assert!(connection.status().await?.is_connecting);
    connection.gate.cancel();

    assert_eq!(waiting.await?, Err(YoutubeError::Cancelled));
    assert_eq!(vault.stored(), None);
    // Cancelling when idle must not poison the next sign-in.
    connection.gate.cancel();
    assert!(!connection.status().await?.is_connecting);
    Ok(())
}

#[tokio::test]
async fn a_failed_exchange_keeps_the_token_that_was_already_stored() -> TestResult {
    let oauth = FakeOAuth {
        exchange: Err(OAuthError::InvalidGrant),
        ..FakeOAuth::granting(TOKEN)
    };
    let (connection, vault) = connection_with(
        MemoryVault::holding(OLD_TOKEN),
        browser_playing(&[Step::Valid]),
        Some(oauth),
        StudioMode::Live,
    );
    let error = connection
        .connect()
        .await
        .err()
        .ok_or("expected a failure")?;
    assert_eq!(error, YoutubeError::Oauth(OAuthError::InvalidGrant));
    assert_eq!(error.code(), "youtube_oauth_invalid_grant");
    assert_eq!(vault.stored().as_deref(), Some(OLD_TOKEN));
    Ok(())
}

#[tokio::test]
async fn reports_a_vault_that_cannot_store_the_token() -> TestResult {
    let (connection, vault) = connection_with(
        MemoryVault {
            fails_on_put: true,
            ..MemoryVault::default()
        },
        browser_playing(&[Step::Valid]),
        Some(FakeOAuth::granting(TOKEN)),
        StudioMode::Live,
    );
    assert_eq!(
        connection.connect().await,
        Err(YoutubeError::Secret(SecretError::Unavailable))
    );
    assert_eq!(vault.stored(), None);
    Ok(())
}

#[tokio::test]
async fn refuses_to_start_without_a_client_id_or_in_the_simulator_profile() -> TestResult {
    let browser = FakeBrowser::default();
    let (unconfigured, _) = connection_with(
        MemoryVault::default(),
        browser.clone(),
        None,
        StudioMode::Live,
    );
    assert_eq!(
        unconfigured.connect().await,
        Err(YoutubeError::NotConfigured)
    );
    assert_eq!(
        unconfigured.status().await?.availability,
        Availability::NotConfigured
    );

    let (simulator, _) = connection_with(
        MemoryVault::default(),
        browser.clone(),
        Some(FakeOAuth::granting(TOKEN)),
        StudioMode::Simulator,
    );
    assert_eq!(
        simulator.connect().await,
        Err(YoutubeError::SimulatorProfile)
    );
    assert_eq!(
        simulator.status().await?.availability,
        Availability::SimulatorProfile
    );
    assert!(browser.opened.lock().map_err(|_| "poisoned")?.is_empty());
    Ok(())
}

#[test]
fn the_browser_only_opens_google_consent_pages() -> TestResult {
    let allowed = Url::parse("https://accounts.google.com/o/oauth2/v2/auth?client_id=x")?;
    assert!(require_google_consent_page(&allowed).is_ok());
    for refused in [
        "http://accounts.google.com/o/oauth2/v2/auth",
        "https://accounts.google.com.evil.example/auth",
        "https://evil.example/accounts.google.com",
        "https://user:pass@accounts.google.com/auth",
        "file:///C:/Windows/System32/calc.exe",
    ] {
        assert_eq!(
            require_google_consent_page(&Url::parse(refused)?),
            Err(YoutubeError::Browser),
            "{refused}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn disconnect_revokes_at_google_and_removes_the_local_token() -> TestResult {
    let oauth = FakeOAuth::granting(TOKEN);
    let revoked = Arc::clone(&oauth.revoked);
    let (connection, vault) = connection_with(
        MemoryVault::holding(OLD_TOKEN),
        FakeBrowser::default(),
        Some(oauth),
        StudioMode::Live,
    );
    let report = connection.disconnect().await?;
    assert_eq!(report.revocation, Revocation::Revoked);
    assert!(!report.status.is_connected);
    assert_eq!(vault.stored(), None);
    assert_eq!(*revoked.lock().map_err(|_| "poisoned")?, [OLD_TOKEN]);
    Ok(())
}

#[tokio::test]
async fn disconnect_still_finishes_when_google_cannot_be_reached() -> TestResult {
    let oauth = FakeOAuth {
        revoke: Err(OAuthError::Unavailable),
        ..FakeOAuth::granting(TOKEN)
    };
    let (connection, vault) = connection_with(
        MemoryVault::holding(OLD_TOKEN),
        FakeBrowser::default(),
        Some(oauth),
        StudioMode::Live,
    );
    let report = connection.disconnect().await?;
    assert_eq!(report.revocation, Revocation::NotConfirmed);
    assert_eq!(vault.stored(), None);
    Ok(())
}

#[tokio::test]
async fn disconnect_without_a_token_or_a_client_id_is_harmless() -> TestResult {
    let (idle, _) = listening(FakeBrowser::default());
    assert_eq!(
        idle.disconnect().await?.revocation,
        Revocation::NotConnected
    );

    let (unconfigured, vault) = connection_with(
        MemoryVault::holding(OLD_TOKEN),
        FakeBrowser::default(),
        None,
        StudioMode::Live,
    );
    let report = unconfigured.disconnect().await?;
    assert_eq!(report.revocation, Revocation::NotConfirmed);
    assert_eq!(vault.stored(), None);
    Ok(())
}

#[test]
fn builds_a_client_only_from_a_usable_client_id() {
    assert!(matches!(google_oauth(None, None), Ok(None)));
    assert!(matches!(google_oauth(Some("  "), Some("secret")), Ok(None)));
    assert!(matches!(
        google_oauth(Some("123.apps.googleusercontent.com"), None),
        Ok(Some(_))
    ));
    assert!(matches!(
        google_oauth(Some("123.apps.googleusercontent.com"), Some("GOCSPX-abc")),
        Ok(Some(_))
    ));
    assert_eq!(
        google_oauth(Some("has space"), None).err(),
        Some(YoutubeError::Oauth(OAuthError::InvalidConfig))
    );
}

#[test]
fn every_error_has_a_stable_code() {
    assert_eq!(YoutubeError::Busy.code(), "youtube_connect_busy");
    assert_eq!(YoutubeError::Cancelled.code(), "youtube_connect_cancelled");
    assert_eq!(YoutubeError::TimedOut.code(), "youtube_connect_timed_out");
    assert_eq!(
        YoutubeError::Secret(SecretError::Unavailable).code(),
        "secret_unavailable"
    );
}

fn broadcast(id: &str, title: &str, chat: Option<&str>, life_cycle: LifeCycle) -> Broadcast {
    Broadcast::new(id, title, chat.map(str::to_owned), life_cycle)
}

fn connected_with(
    broadcasts: Vec<Broadcast>,
) -> (Connection, Arc<MemoryVault>, Arc<Mutex<Vec<String>>>) {
    let discovery = FakeDiscovery {
        result: Ok(broadcasts),
        ..FakeDiscovery::default()
    };
    let tokens_seen = Arc::clone(&discovery.tokens_seen);
    let (connection, vault) = connection_discovering(
        MemoryVault::holding(OLD_TOKEN),
        FakeBrowser::default(),
        Some(FakeOAuth::granting(TOKEN)),
        discovery,
        StudioMode::Live,
    );
    (connection, vault, tokens_seen)
}

#[tokio::test]
async fn lists_broadcasts_with_a_fresh_access_token_and_says_which_can_be_picked() -> TestResult {
    let (connection, _, tokens_seen) = connected_with(vec![
        broadcast("b-live", "Đố vui", Some("chat-1"), LifeCycle::Live),
        broadcast("b-test", "Thử", Some("chat-2"), LifeCycle::NotLive),
        broadcast("b-nochat", "Không chat", None, LifeCycle::Live),
    ]);

    let choices = connection.list_broadcasts().await?;

    assert_eq!(
        choices
            .iter()
            .map(|choice| (choice.broadcast_id.as_str(), choice.unavailable_reason))
            .collect::<Vec<_>>(),
        [
            ("b-live", None),
            ("b-test", Some("youtube_discovery_not_live")),
            ("b-nochat", Some("youtube_discovery_no_live_chat")),
        ]
    );
    assert_eq!(*tokens_seen.lock().map_err(|_| "poisoned")?, [ACCESS]);
    let shown = serde_json::to_string(&choices)?;
    assert!(!shown.contains("chat-1") && !shown.contains(ACCESS));
    assert!(!connection.gate.is_busy());
    Ok(())
}

#[tokio::test]
async fn a_rotated_refresh_token_replaces_the_stored_one() -> TestResult {
    let oauth = FakeOAuth {
        refresh: Ok((ACCESS, Some("1//rotated-refresh-token"))),
        ..FakeOAuth::granting(TOKEN)
    };
    let (connection, vault) = connection_discovering(
        MemoryVault::holding(OLD_TOKEN),
        FakeBrowser::default(),
        Some(oauth),
        FakeDiscovery::default(),
        StudioMode::Live,
    );
    connection.list_broadcasts().await?;
    assert_eq!(vault.stored().as_deref(), Some("1//rotated-refresh-token"));
    Ok(())
}

#[tokio::test]
async fn listing_needs_a_connected_channel_and_reports_a_revoked_grant() -> TestResult {
    let (idle, _) = listening(FakeBrowser::default());
    assert_eq!(
        idle.list_broadcasts().await,
        Err(YoutubeError::NotConnected)
    );

    let oauth = FakeOAuth {
        refresh: Err(OAuthError::InvalidGrant),
        ..FakeOAuth::granting(TOKEN)
    };
    let (revoked, vault) = connection_with(
        MemoryVault::holding(OLD_TOKEN),
        FakeBrowser::default(),
        Some(oauth),
        StudioMode::Live,
    );
    let error = revoked
        .list_broadcasts()
        .await
        .err()
        .ok_or("expected a failure")?;
    assert_eq!(error.code(), "youtube_oauth_invalid_grant");
    assert_eq!(vault.stored().as_deref(), Some(OLD_TOKEN));
    Ok(())
}

#[tokio::test]
async fn youtube_failures_keep_their_own_code() -> TestResult {
    let discovery = FakeDiscovery {
        result: Err(DiscoveryError::QuotaExceeded),
        ..FakeDiscovery::default()
    };
    let (connection, _) = connection_discovering(
        MemoryVault::holding(OLD_TOKEN),
        FakeBrowser::default(),
        Some(FakeOAuth::granting(TOKEN)),
        discovery,
        StudioMode::Live,
    );
    let error = connection
        .list_broadcasts()
        .await
        .err()
        .ok_or("expected a failure")?;
    assert_eq!(error.code(), "youtube_discovery_quota_exceeded");
    assert!(!connection.gate.is_busy());
    Ok(())
}

#[tokio::test]
async fn picking_a_live_broadcast_keeps_its_chat_natively_and_shows_only_the_title() -> TestResult {
    let (connection, _, _) = connected_with(vec![broadcast(
        "b-live",
        "Đố vui",
        Some("chat-1"),
        LifeCycle::Live,
    )]);

    let status = connection.select_broadcast("b-live").await?;

    assert_eq!(status.selected_broadcast_title.as_deref(), Some("Đố vui"));
    assert!(!status.is_connecting);
    let chat = connection
        .gate
        .selected_live_chat()
        .ok_or("nothing selected")?;
    assert_eq!(
        (chat.broadcast_id(), chat.live_chat_id()),
        ("b-live", "chat-1")
    );
    assert!(!serde_json::to_string(&status)?.contains("chat-1"));
    Ok(())
}

#[tokio::test]
async fn a_broadcast_that_is_gone_or_not_live_cannot_be_picked_and_changes_nothing() -> TestResult {
    let (connection, _, _) = connected_with(vec![
        broadcast("b-live", "Đố vui", Some("chat-1"), LifeCycle::Live),
        broadcast("b-test", "Thử", Some("chat-2"), LifeCycle::NotLive),
    ]);
    connection.select_broadcast("b-live").await?;

    assert_eq!(
        connection.select_broadcast("made-up-by-the-window").await,
        Err(YoutubeError::BroadcastUnavailable)
    );
    assert_eq!(
        connection.select_broadcast("b-test").await,
        Err(YoutubeError::Discovery(DiscoveryError::NotLive))
    );
    let chat = connection
        .gate
        .selected_live_chat()
        .ok_or("selection lost")?;
    assert_eq!(chat.broadcast_id(), "b-live");
    Ok(())
}

#[tokio::test]
async fn disconnecting_forgets_the_picked_broadcast() -> TestResult {
    let (connection, _, _) = connected_with(vec![broadcast(
        "b-live",
        "Đố vui",
        Some("chat-1"),
        LifeCycle::Live,
    )]);
    connection.select_broadcast("b-live").await?;

    let report = connection.disconnect().await?;

    assert_eq!(report.status.selected_broadcast_title, None);
    assert!(connection.gate.selected_live_chat().is_none());
    Ok(())
}

#[tokio::test]
async fn listing_is_refused_without_a_client_id_in_the_simulator_and_while_busy() -> TestResult {
    let (unconfigured, _) = connection_with(
        MemoryVault::holding(OLD_TOKEN),
        FakeBrowser::default(),
        None,
        StudioMode::Live,
    );
    assert_eq!(
        unconfigured.list_broadcasts().await,
        Err(YoutubeError::NotConfigured)
    );

    let (simulator, _) = connection_with(
        MemoryVault::default(),
        FakeBrowser::default(),
        Some(FakeOAuth::granting(TOKEN)),
        StudioMode::Simulator,
    );
    assert_eq!(
        simulator.list_broadcasts().await,
        Err(YoutubeError::SimulatorProfile)
    );

    let browser = FakeBrowser::default();
    let (waiting, _) = listening(browser.clone());
    let waiting = Arc::new(waiting);
    let sign_in = tokio::spawn({
        let waiting = Arc::clone(&waiting);
        async move { waiting.connect().await }
    });
    wait_until_opened(&browser).await?;
    assert_eq!(waiting.list_broadcasts().await, Err(YoutubeError::Busy));
    waiting.gate.cancel();
    assert_eq!(sign_in.await?, Err(YoutubeError::Cancelled));
    Ok(())
}
