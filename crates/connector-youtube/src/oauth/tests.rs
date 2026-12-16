use super::*;
use axum::{
    Router,
    extract::State,
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ACCESS: &str = "ya29.a0-access_token";
const REFRESH: &str = "1//0g-refresh_token";

fn config() -> Result<ClientConfig, OAuthError> {
    ClientConfig::new(
        "client-1.apps.googleusercontent.com",
        Some("GOCSPX-desktop"),
    )
}

fn counting_random() -> impl FnMut(&mut [u8]) -> Result<(), OAuthError> {
    let mut next = 0_u8;
    move |buffer| {
        for byte in buffer {
            *byte = next;
            next = next.wrapping_add(1);
        }
        Ok(())
    }
}

fn pending(port: u16) -> Result<(Url, PendingAuthorization), OAuthError> {
    begin_with(
        &config()?,
        GOOGLE_AUTHORIZATION_ENDPOINT,
        port,
        counting_random(),
    )
}

/// Form fields of one request the mock server received, keyed by name.
#[derive(Debug, Clone)]
struct Received {
    path: String,
    form: HashMap<String, String>,
}

#[derive(Default)]
struct Mock {
    replies: Mutex<VecDeque<(StatusCode, &'static str, String)>>,
    received: Mutex<Vec<Received>>,
}

impl Mock {
    fn reply(&self, status: StatusCode, content_type: &'static str, body: impl Into<String>) {
        if let Ok(mut replies) = self.replies.lock() {
            replies.push_back((status, content_type, body.into()));
        }
    }

    fn received(&self) -> Vec<Received> {
        self.received.lock().map(|r| r.clone()).unwrap_or_default()
    }
}

async fn handle(State(mock): State<Arc<Mock>>, uri: Uri, body: String) -> Response {
    let form = Url::parse(&format!("http://form.test/?{body}"))
        .map(|url| url.query_pairs().into_owned().collect())
        .unwrap_or_default();
    if let Ok(mut received) = mock.received.lock() {
        received.push(Received {
            path: uri.path().to_owned(),
            form,
        });
    }
    let reply = mock.replies.lock().ok().and_then(|mut r| r.pop_front());
    match reply {
        Some((status, content_type, body)) => {
            (status, [(header::CONTENT_TYPE, content_type)], body).into_response()
        }
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn serve() -> Result<(Arc<Mock>, OAuthClient), Box<dyn std::error::Error>> {
    let mock = Arc::new(Mock::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let router = Router::new().fallback(handle).with_state(Arc::clone(&mock));
    tokio::spawn(async move { axum::serve(listener, router).await });
    let client = OAuthClient::build(
        config()?,
        Url::parse(&format!("http://{address}/token"))?,
        Url::parse(&format!("http://{address}/revoke"))?,
        false,
    )?;
    Ok((mock, client))
}

fn grant_json(scope: &str, refresh: Option<&str>) -> String {
    let refresh = refresh.map_or_else(String::new, |token| {
        format!(r#","refresh_token":"{token}""#)
    });
    format!(
        r#"{{"access_token":"{ACCESS}","expires_in":3599,"token_type":"Bearer","scope":"{scope}"{refresh}}}"#
    )
}

const JSON: &str = "application/json; charset=utf-8";

#[test]
fn s256_challenge_matches_the_rfc_7636_example() {
    assert_eq!(
        code_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn authorization_url_requests_offline_readonly_access_with_pkce() -> TestResult {
    let (url, pending) = pending(53_682)?;
    assert_eq!(
        url.origin().ascii_serialization(),
        "https://accounts.google.com"
    );
    let params: HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(params["client_id"], "client-1.apps.googleusercontent.com");
    assert_eq!(params["redirect_uri"], "http://127.0.0.1:53682/");
    assert_eq!(params["response_type"], "code");
    assert_eq!(params["scope"], YOUTUBE_READONLY_SCOPE);
    assert_eq!(params["code_challenge_method"], "S256");
    assert_eq!(
        params["code_challenge"],
        code_challenge(pending.verifier.expose())
    );
    assert_eq!(params["state"], pending.state.expose());
    assert_eq!(params["access_type"], "offline");
    assert_eq!(params["prompt"], "consent");
    assert_eq!(pending.verifier.expose().len(), 43);
    // The client secret and verifier never appear in the browser URL.
    assert!(!url.as_str().contains("GOCSPX"));
    assert!(!url.as_str().contains(pending.verifier.expose()));
    Ok(())
}

#[test]
fn each_login_gets_fresh_state_and_verifier_from_the_os_random_source() -> TestResult {
    let (_, first) = begin_authorization(&config()?, 50_000)?;
    let (_, second) = begin_authorization(&config()?, 50_000)?;
    assert_ne!(first.state, second.state);
    assert_ne!(first.verifier, second.verifier);
    assert!(matches!(
        begin_authorization(&config()?, 0),
        Err(OAuthError::InvalidConfig)
    ));
    Ok(())
}

#[test]
fn callback_accepts_only_the_matching_state_and_a_single_code() -> TestResult {
    let (_, pending) = pending(50_000)?;
    let state = pending.state.expose().to_owned();
    let code = pending.accept_callback(&format!(
        "/?state={state}&code=4%2F0AY-code&scope={YOUTUBE_READONLY_SCOPE}"
    ))?;
    assert_eq!(code.expose(), "4/0AY-code");
    let cases = [
        ("/?code=abc".to_owned(), OAuthError::StateMismatch),
        (
            "/?state=forged&code=abc".to_owned(),
            OAuthError::StateMismatch,
        ),
        (
            format!("/?state={state}&error=access_denied"),
            OAuthError::Denied,
        ),
        (
            "/?error=access_denied".to_owned(),
            OAuthError::StateMismatch,
        ),
        (
            format!("/?state={state}&error=server_error"),
            OAuthError::InvalidCallback,
        ),
        (format!("/?state={state}"), OAuthError::InvalidCallback),
        (
            format!("/?state={state}&code=a&code=b"),
            OAuthError::InvalidCallback,
        ),
        (
            format!("/?state={state}&state={state}&code=a"),
            OAuthError::InvalidCallback,
        ),
        (
            format!("/other?state={state}&code=a"),
            OAuthError::InvalidCallback,
        ),
        (
            format!("//evil.test/?state={state}&code=a"),
            OAuthError::InvalidCallback,
        ),
        (
            format!("/?state={state}&code=has%20space"),
            OAuthError::InvalidCallback,
        ),
        (
            format!("/?state={state}&code={}", "a".repeat(2049)),
            OAuthError::InvalidCallback,
        ),
    ];
    for (target, expected) in cases {
        assert_eq!(pending.accept_callback(&target), Err(expected), "{target}");
    }
    Ok(())
}

#[test]
fn secrets_never_show_in_debug_output() -> TestResult {
    let (_, pending) = pending(50_000)?;
    let debug = format!("{pending:?} {:?}", config()?);
    assert!(!debug.contains(pending.verifier.expose()));
    assert!(!debug.contains(pending.state.expose()));
    assert!(!debug.contains("GOCSPX"));
    assert!(ClientConfig::new("", None).is_err());
    assert!(ClientConfig::new("client id", None).is_err());
    assert!(ClientConfig::new("client", Some("")).is_err());
    Ok(())
}

#[tokio::test]
async fn exchange_sends_the_verifier_and_returns_both_tokens() -> TestResult {
    let (mock, client) = serve().await?;
    mock.reply(
        StatusCode::OK,
        JSON,
        grant_json(YOUTUBE_READONLY_SCOPE, Some(REFRESH)),
    );
    let (_, pending) = pending(50_000)?;
    let verifier = pending.verifier.expose().to_owned();
    let code =
        pending.accept_callback(&format!("/?state={}&code=one-time", pending.state.expose()))?;
    let grant = client.exchange(pending, code).await?;
    assert_eq!(grant.access_token().expose(), ACCESS);
    assert_eq!(
        grant.refresh_token().map(RefreshToken::expose),
        Some(REFRESH)
    );
    assert_eq!(grant.expires_in(), Duration::from_secs(3599));
    let debug = format!("{grant:?}");
    assert!(!debug.contains(ACCESS) && !debug.contains(REFRESH));
    let received = mock.received();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].path, "/token");
    let form = &received[0].form;
    assert_eq!(form["grant_type"], "authorization_code");
    assert_eq!(form["code"], "one-time");
    assert_eq!(form["code_verifier"], verifier);
    assert_eq!(form["redirect_uri"], "http://127.0.0.1:50000/");
    assert_eq!(form["client_id"], "client-1.apps.googleusercontent.com");
    assert_eq!(form["client_secret"], "GOCSPX-desktop");
    Ok(())
}

#[tokio::test]
async fn exchange_rejects_a_grant_without_youtube_scope_or_refresh_token() -> TestResult {
    let (mock, client) = serve().await?;
    mock.reply(
        StatusCode::OK,
        JSON,
        grant_json("openid email", Some(REFRESH)),
    );
    mock.reply(
        StatusCode::OK,
        JSON,
        grant_json(YOUTUBE_READONLY_SCOPE, None),
    );
    for expected in [OAuthError::ScopeNotGranted, OAuthError::InvalidResponse] {
        let (_, pending) = pending(50_000)?;
        let code =
            pending.accept_callback(&format!("/?state={}&code=c", pending.state.expose()))?;
        assert_eq!(client.exchange(pending, code).await.err(), Some(expected));
    }
    assert!(OAuthError::ScopeNotGranted.requires_reconnect());
    Ok(())
}

#[tokio::test]
async fn refresh_maps_google_errors_to_reconnect_retry_or_config_problems() -> TestResult {
    let (mock, client) = serve().await?;
    let token = RefreshToken::from_vault(REFRESH.to_owned())?;
    mock.reply(
        StatusCode::OK,
        JSON,
        grant_json(YOUTUBE_READONLY_SCOPE, None),
    );
    let grant = client.refresh(&token).await?;
    assert!(grant.refresh_token().is_none());
    assert_eq!(mock.received()[0].form["refresh_token"], REFRESH);
    assert_eq!(mock.received()[0].form["grant_type"], "refresh_token");
    let rotated = "1//0g-rotated";
    mock.reply(
        StatusCode::OK,
        JSON,
        grant_json(YOUTUBE_READONLY_SCOPE, Some(rotated)),
    );
    let rotated_grant = client.refresh(&token).await?;
    assert_eq!(
        rotated_grant.refresh_token().map(RefreshToken::expose),
        Some(rotated)
    );
    let cases = [
        (
            StatusCode::BAD_REQUEST,
            JSON,
            r#"{"error":"invalid_grant","error_description":"Token has been expired or revoked."}"#,
            OAuthError::InvalidGrant,
        ),
        (
            StatusCode::UNAUTHORIZED,
            JSON,
            r#"{"error":"invalid_client"}"#,
            OAuthError::InvalidClient,
        ),
        (
            StatusCode::BAD_REQUEST,
            JSON,
            r#"{"error":"invalid_request"}"#,
            OAuthError::Rejected,
        ),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "text/html",
            "<html>down</html>",
            OAuthError::Unavailable,
        ),
        (
            StatusCode::TOO_MANY_REQUESTS,
            JSON,
            "{}",
            OAuthError::Unavailable,
        ),
        (
            StatusCode::OK,
            "text/html",
            "<html>captive portal</html>",
            OAuthError::InvalidResponse,
        ),
        (
            StatusCode::OK,
            JSON,
            r#"{"access_token":"x","expires_in":5,"token_type":"Bearer","scope":"https://www.googleapis.com/auth/youtube.readonly"}"#,
            OAuthError::InvalidResponse,
        ),
        (StatusCode::FOUND, JSON, "{}", OAuthError::InvalidResponse),
    ];
    for (status, content_type, body, expected) in cases {
        mock.reply(status, content_type, body);
        assert_eq!(
            client.refresh(&token).await.err(),
            Some(expected),
            "{status}"
        );
    }
    assert!(OAuthError::InvalidGrant.requires_reconnect());
    assert!(OAuthError::Unavailable.is_retryable());
    assert!(!OAuthError::InvalidClient.is_retryable());
    Ok(())
}

#[tokio::test]
async fn oversized_responses_are_refused_without_reading_them_fully() -> TestResult {
    let (mock, client) = serve().await?;
    let token = RefreshToken::from_vault(REFRESH.to_owned())?;
    let padding = "x".repeat(MAX_RESPONSE_BYTES_FOR_TEST);
    mock.reply(StatusCode::OK, JSON, format!(r#"{{"pad":"{padding}"}}"#));
    assert_eq!(
        client.refresh(&token).await.err(),
        Some(OAuthError::InvalidResponse)
    );
    Ok(())
}

const MAX_RESPONSE_BYTES_FOR_TEST: usize = 16 * 1024;

#[tokio::test]
async fn revoke_is_idempotent_and_reports_outages() -> TestResult {
    let (mock, client) = serve().await?;
    let token = RefreshToken::from_vault(REFRESH.to_owned())?;
    mock.reply(StatusCode::OK, JSON, "{}");
    client.revoke(&token).await?;
    assert_eq!(mock.received()[0].path, "/revoke");
    assert_eq!(mock.received()[0].form["token"], REFRESH);
    mock.reply(
        StatusCode::BAD_REQUEST,
        JSON,
        r#"{"error":"invalid_token"}"#,
    );
    client.revoke(&token).await?;
    mock.reply(StatusCode::BAD_GATEWAY, "text/html", "");
    assert_eq!(
        client.revoke(&token).await.err(),
        Some(OAuthError::Unavailable)
    );
    mock.reply(
        StatusCode::BAD_REQUEST,
        JSON,
        r#"{"error":"invalid_request"}"#,
    );
    assert_eq!(
        client.revoke(&token).await.err(),
        Some(OAuthError::InvalidResponse)
    );
    Ok(())
}

#[tokio::test]
async fn an_unreachable_endpoint_is_retryable_and_names_no_url() -> TestResult {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    drop(listener);
    let client = OAuthClient::build(
        config()?,
        Url::parse(&format!("http://{address}/token"))?,
        Url::parse(&format!("http://{address}/revoke"))?,
        false,
    )?;
    let error = client
        .refresh(&RefreshToken::from_vault(REFRESH.to_owned())?)
        .await
        .err()
        .ok_or("expected a transport failure")?;
    assert!(error.is_retryable());
    assert!(!error.to_string().contains("127.0.0.1"));
    Ok(())
}

#[test]
fn vault_tokens_are_validated_before_use() {
    assert!(RefreshToken::from_vault(String::new()).is_err());
    assert!(RefreshToken::from_vault("has space".to_owned()).is_err());
    assert!(RefreshToken::from_vault("a".repeat(4097)).is_err());
    assert!(RefreshToken::from_vault(REFRESH.to_owned()).is_ok());
}
