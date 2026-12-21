use super::*;
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use std::sync::{Arc, Mutex};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const TOKEN: &str = "ya29.a0-access_token";
const JSON: &str = "application/json; charset=utf-8";

#[derive(Default)]
struct Mock {
    reply: Mutex<Option<(StatusCode, Vec<u8>)>>,
    requests: Mutex<Vec<(String, Option<String>)>>,
}

impl Mock {
    fn reply(&self, status: StatusCode, body: impl Into<Vec<u8>>) {
        if let Ok(mut reply) = self.reply.lock() {
            *reply = Some((status, body.into()));
        }
    }

    fn requests(&self) -> Vec<(String, Option<String>)> {
        self.requests.lock().map(|r| r.clone()).unwrap_or_default()
    }
}

async fn handle(State(mock): State<Arc<Mock>>, uri: Uri, headers: HeaderMap) -> Response {
    let authorization = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    if let Ok(mut requests) = mock.requests.lock() {
        requests.push((uri.to_string(), authorization));
    }
    let reply = mock.reply.lock().ok().and_then(|reply| reply.clone());
    match reply {
        Some((status, body)) => (status, [(header::CONTENT_TYPE, JSON)], body).into_response(),
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn serve() -> Result<(Arc<Mock>, LiveDiscoveryClient), Box<dyn std::error::Error>> {
    let mock = Arc::new(Mock::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let router = Router::new().fallback(handle).with_state(Arc::clone(&mock));
    tokio::spawn(async move { axum::serve(listener, router).await });
    let client = LiveDiscoveryClient::build(Url::parse(&format!("http://{address}/live"))?, false)?;
    Ok((mock, client))
}

fn token() -> Result<AccessToken, crate::oauth::OAuthError> {
    AccessToken::parse(TOKEN.to_owned())
}

fn item(id: &str, title: &str, chat: Option<&str>, status: &str) -> String {
    let chat = chat.map_or_else(String::new, |chat| format!(r#","liveChatId":"{chat}""#));
    format!(
        r#"{{"id":"{id}","snippet":{{"title":"{title}"{chat}}},"status":{{"lifeCycleStatus":"{status}"}}}}"#
    )
}

fn list(items: &[String]) -> String {
    format!(r#"{{"items":[{}]}}"#, items.join(","))
}

#[tokio::test]
async fn lists_active_broadcasts_with_a_bearer_token_and_minimal_fields() -> TestResult {
    let (mock, client) = serve().await?;
    mock.reply(
        StatusCode::OK,
        list(&[item("b-1", "Đố vui tối nay", Some("chat-1"), "live")]),
    );

    let broadcasts = client.list_active(&token()?).await?;

    assert_eq!(broadcasts.len(), 1);
    assert_eq!(broadcasts[0].broadcast_id(), "b-1");
    assert_eq!(broadcasts[0].title(), "Đố vui tối nay");
    assert_eq!(broadcasts[0].life_cycle(), LifeCycle::Live);
    let requests = mock.requests();
    assert_eq!(requests.len(), 1);
    let (target, authorization) = &requests[0];
    assert_eq!(
        authorization.as_deref(),
        Some(format!("Bearer {TOKEN}").as_str())
    );
    let query: Vec<(String, String)> = Url::parse(&format!("http://x{target}"))?
        .query_pairs()
        .into_owned()
        .collect();
    let value = |name: &str| {
        query
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(value("broadcastStatus"), Some("active"));
    assert_eq!(value("part"), Some("id,snippet,status"));
    assert_eq!(value("maxResults"), Some("50"));
    assert_eq!(value("fields"), Some(FIELDS));
    assert!(
        !target.contains(TOKEN),
        "the token must travel in a header, not the URL"
    );
    Ok(())
}

#[tokio::test]
async fn only_a_live_broadcast_with_a_chat_becomes_a_live_chat_target() -> TestResult {
    let (mock, client) = serve().await?;
    mock.reply(
        StatusCode::OK,
        list(&[
            item("live-1", "A", Some("chat-a"), "live"),
            item("testing-1", "B", Some("chat-b"), "testing"),
            item("nochat-1", "C", None, "live"),
        ]),
    );
    let broadcasts = client.list_active(&token()?).await?;
    assert_eq!(broadcasts.len(), 3);

    let chat = broadcasts[0].live_chat()?;
    assert_eq!(
        (chat.broadcast_id(), chat.live_chat_id(), chat.title()),
        ("live-1", "chat-a", "A")
    );
    assert_eq!(broadcasts[1].live_chat(), Err(DiscoveryError::NotLive));
    assert_eq!(broadcasts[2].live_chat(), Err(DiscoveryError::NoLiveChat));
    Ok(())
}

#[tokio::test]
async fn skips_entries_it_cannot_trust_without_failing_the_list() -> TestResult {
    let (mock, client) = serve().await?;
    mock.reply(
        StatusCode::OK,
        format!(
            r#"{{"items":[{{"snippet":{{"title":"no id"}}}},{{"id":"has space","snippet":{{}}}},{{"id":"no-snippet"}},{}]}}"#,
            item("ok-1", "Good", Some("chat\\u0000x"), "live")
        ),
    );
    let broadcasts = client.list_active(&token()?).await?;
    assert_eq!(broadcasts.len(), 1);
    assert_eq!(broadcasts[0].broadcast_id(), "ok-1");
    // A chat ID that is not printable ASCII is dropped, so the broadcast has no usable chat.
    assert_eq!(broadcasts[0].live_chat(), Err(DiscoveryError::NoLiveChat));
    Ok(())
}

#[tokio::test]
async fn an_empty_channel_is_an_empty_list_not_an_error() -> TestResult {
    let (mock, client) = serve().await?;
    mock.reply(StatusCode::OK, "{}");
    assert!(client.list_active(&token()?).await?.is_empty());
    Ok(())
}

#[test]
fn titles_lose_control_characters_and_stay_short() {
    assert_eq!(display_title(Some("  Đố\nvui\t\u{7} ")), "Đốvui");
    assert_eq!(display_title(Some("   ")), UNTITLED);
    assert_eq!(display_title(None), UNTITLED);
    let long = "đ".repeat(MAX_TITLE_CHARS + 50);
    assert_eq!(display_title(Some(&long)).chars().count(), MAX_TITLE_CHARS);
}

#[tokio::test]
async fn maps_youtube_failures_to_actions_for_the_person() -> TestResult {
    let (mock, client) = serve().await?;
    let reason = |reason: &str| format!(r#"{{"error":{{"errors":[{{"reason":"{reason}"}}]}}}}"#);
    let cases = [
        (401, reason("authError"), DiscoveryError::Unauthorized),
        (403, reason("quotaExceeded"), DiscoveryError::QuotaExceeded),
        (
            403,
            reason("rateLimitExceeded"),
            DiscoveryError::RateLimited,
        ),
        (429, String::new(), DiscoveryError::RateLimited),
        (
            403,
            reason("liveStreamingNotEnabled"),
            DiscoveryError::LiveStreamingNotEnabled,
        ),
        (
            403,
            reason("insufficientPermissions"),
            DiscoveryError::Forbidden,
        ),
        (
            503,
            "<html>down</html>".to_owned(),
            DiscoveryError::Unavailable,
        ),
        (400, reason("badRequest"), DiscoveryError::InvalidResponse),
    ];
    for (status, body, expected) in cases {
        mock.reply(StatusCode::from_u16(status)?, body);
        assert_eq!(
            client.list_active(&token()?).await,
            Err(expected),
            "{status}"
        );
    }
    assert!(DiscoveryError::Unauthorized.requires_reconnect());
    assert!(!DiscoveryError::Forbidden.requires_reconnect());
    assert!(DiscoveryError::RateLimited.is_retryable());
    assert!(!DiscoveryError::QuotaExceeded.is_retryable());
    Ok(())
}

#[tokio::test]
async fn rejects_malformed_or_oversized_success_bodies() -> TestResult {
    let (mock, client) = serve().await?;
    mock.reply(StatusCode::OK, "not json");
    assert_eq!(
        client.list_active(&token()?).await,
        Err(DiscoveryError::InvalidResponse)
    );
    mock.reply(StatusCode::OK, vec![b' '; MAX_RESPONSE_BYTES + 1]);
    assert_eq!(
        client.list_active(&token()?).await,
        Err(DiscoveryError::InvalidResponse)
    );
    Ok(())
}

#[tokio::test]
async fn a_dead_server_is_unavailable_and_errors_never_carry_the_address() -> TestResult {
    let (_, client) = serve().await?;
    let dead = LiveDiscoveryClient::build(Url::parse("http://127.0.0.1:9/live")?, false)?;
    let error = dead
        .list_active(&token()?)
        .await
        .err()
        .ok_or("expected a failure")?;
    assert_eq!(error, DiscoveryError::Unavailable);
    assert!(!format!("{error:?} {error}").contains("127.0.0.1"));
    assert!(!format!("{client:?}").contains("127.0.0.1"));
    Ok(())
}
