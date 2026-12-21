use super::*;
use crate::map_transport_error;
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use live_quiz_connector_core::ConnectorErrorCode;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PAGE: &str = r#"{"kind":"youtube#liveChatMessageListResponse","nextPageToken":"t-2","pollingIntervalMillis":5000,"items":[]}"#;

struct Reply {
    status: StatusCode,
    headers: Vec<(&'static str, &'static str)>,
    body: Vec<u8>,
}

fn reply(status: u16, body: impl Into<Vec<u8>>) -> Result<Reply, StatusCode> {
    Ok(Reply {
        status: StatusCode::from_u16(status).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        headers: Vec::new(),
        body: body.into(),
    })
}

#[derive(Default)]
struct Mock {
    replies: Mutex<VecDeque<Reply>>,
    requests: Mutex<Vec<(String, Option<String>)>>,
}

impl Mock {
    fn push(&self, reply: Reply) {
        if let Ok(mut replies) = self.replies.lock() {
            replies.push_back(reply);
        }
    }

    fn requests(&self) -> Vec<(String, Option<String>)> {
        self.requests.lock().map(|r| r.clone()).unwrap_or_default()
    }
}

async fn handle(State(mock): State<Arc<Mock>>, uri: Uri, headers: HeaderMap) -> Response {
    let authorization = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    if let Ok(mut requests) = mock.requests.lock() {
        requests.push((uri.to_string(), authorization));
    }
    let next = mock.replies.lock().ok().and_then(|mut r| r.pop_front());
    match next {
        Some(reply) => {
            let mut response = (reply.status, reply.body).into_response();
            for (name, value) in reply.headers {
                if let (Ok(name), Ok(value)) = (
                    axum::http::HeaderName::from_bytes(name.as_bytes()),
                    axum::http::HeaderValue::from_str(value),
                ) {
                    response.headers_mut().insert(name, value);
                }
            }
            response
        }
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Hands out `old-token` until it is invalidated, then `new-token`.
#[derive(Default)]
struct Tokens {
    invalidated: AtomicUsize,
    fails: bool,
}

impl AccessTokenSource for Tokens {
    fn access_token(&self) -> impl Future<Output = Result<AccessToken, TransportError>> + Send {
        let result = if self.fails {
            Err(TransportError {
                status: Some(401),
                reason: Some("authError".to_owned()),
                retry_after_ms: None,
            })
        } else {
            let name = if self.invalidated.load(Ordering::SeqCst) == 0 {
                "ya29.old-token"
            } else {
                "ya29.new-token"
            };
            AccessToken::parse(name.to_owned()).map_err(|_| network_failure())
        };
        std::future::ready(result)
    }

    fn invalidate(&self) {
        self.invalidated.fetch_add(1, Ordering::SeqCst);
    }
}

async fn serve(
    tokens: Tokens,
) -> Result<(Arc<Mock>, HttpChatTransport<Tokens>), Box<dyn std::error::Error>> {
    let mock = Arc::new(Mock::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let router = Router::new().fallback(handle).with_state(Arc::clone(&mock));
    tokio::spawn(async move { axum::serve(listener, router).await });
    let transport = HttpChatTransport::build(
        Url::parse(&format!("http://{address}/chat"))?,
        false,
        tokens,
    )
    .map_err(|_| "could not build the transport")?;
    Ok((mock, transport))
}

#[tokio::test]
async fn requests_a_page_with_a_bearer_header_and_never_puts_the_token_in_the_url() -> TestResult {
    let (mock, mut transport) = serve(Tokens::default()).await?;
    mock.push(reply(200, PAGE).map_err(|_| "status")?);

    let page = transport.fetch("chat-1", Some("t-1")).await?;

    assert_eq!(page["nextPageToken"], "t-2");
    let requests = mock.requests();
    assert_eq!(requests.len(), 1);
    let (target, authorization) = &requests[0];
    assert_eq!(authorization.as_deref(), Some("Bearer ya29.old-token"));
    let url = Url::parse(&format!("http://x{target}"))?;
    let query: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    let value = |name: &str| {
        query
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(url.path(), "/chat");
    assert_eq!(value("liveChatId"), Some("chat-1"));
    assert_eq!(value("pageToken"), Some("t-1"));
    assert_eq!(value("part"), Some("snippet,authorDetails"));
    assert!(!target.contains("ya29"));

    mock.push(reply(200, PAGE).map_err(|_| "status")?);
    transport.fetch("chat-1", None).await?;
    assert!(!mock.requests()[1].0.contains("pageToken"));
    Ok(())
}

#[tokio::test]
async fn a_rejected_token_is_replaced_once_and_the_page_is_requested_again() -> TestResult {
    let (mock, mut transport) = serve(Tokens::default()).await?;
    mock.push(reply(401, "{}").map_err(|_| "status")?);
    mock.push(reply(200, PAGE).map_err(|_| "status")?);

    transport.fetch("chat-1", None).await?;

    let authorizations: Vec<_> = mock.requests().into_iter().map(|(_, a)| a).collect();
    assert_eq!(
        authorizations,
        [
            Some("Bearer ya29.old-token".to_owned()),
            Some("Bearer ya29.new-token".to_owned())
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_token_that_is_rejected_twice_is_reported_as_unauthorized() -> TestResult {
    let (mock, mut transport) = serve(Tokens::default()).await?;
    mock.push(reply(401, "{}").map_err(|_| "status")?);
    mock.push(reply(401, "{}").map_err(|_| "status")?);
    let error = transport
        .fetch("chat-1", None)
        .await
        .err()
        .ok_or("expected")?;
    assert_eq!(error.status, Some(401));
    assert_eq!(mock.requests().len(), 2, "only one retry");
    assert_eq!(
        map_transport_error(&error).code,
        ConnectorErrorCode::Unauthorized
    );
    Ok(())
}

#[tokio::test]
async fn no_token_means_no_request() -> TestResult {
    let (mock, mut transport) = serve(Tokens {
        fails: true,
        ..Tokens::default()
    })
    .await?;
    let error = transport
        .fetch("chat-1", None)
        .await
        .err()
        .ok_or("expected")?;
    assert_eq!(error.status, Some(401));
    assert!(mock.requests().is_empty());
    Ok(())
}

#[tokio::test]
async fn carries_the_reason_and_retry_after_of_a_youtube_error() -> TestResult {
    let (mock, mut transport) = serve(Tokens::default()).await?;
    let body = r#"{"error":{"errors":[{"reason":"rateLimitExceeded"}]}}"#;
    mock.push(Reply {
        headers: vec![("retry-after", "7")],
        ..reply(403, body).map_err(|_| "status")?
    });
    let error = transport
        .fetch("chat-1", None)
        .await
        .err()
        .ok_or("expected")?;
    assert_eq!(error.status, Some(403));
    assert_eq!(error.reason.as_deref(), Some("rateLimitExceeded"));
    assert_eq!(error.retry_after_ms, Some(7_000));
    let mapped = map_transport_error(&error);
    assert_eq!(mapped.code, ConnectorErrorCode::RateLimited);
    assert_eq!(mapped.retry_after_ms, Some(7_000));

    mock.push(Reply {
        headers: vec![("retry-after", "999999")],
        ..reply(503, "").map_err(|_| "status")?
    });
    let error = transport
        .fetch("chat-1", None)
        .await
        .err()
        .ok_or("expected")?;
    assert_eq!(error.retry_after_ms, Some(MAX_RETRY_AFTER_MS));

    mock.push(
        reply(403, r#"{"error":{"errors":[{"reason":"liveChatEnded"}]}}"#).map_err(|_| "status")?,
    );
    let error = transport
        .fetch("chat-1", None)
        .await
        .err()
        .ok_or("expected")?;
    assert_eq!(
        map_transport_error(&error).code,
        ConnectorErrorCode::LiveEnded
    );
    Ok(())
}

#[tokio::test]
async fn an_unreadable_or_oversized_success_is_a_platform_change_not_a_retry_loop() -> TestResult {
    let (mock, mut transport) = serve(Tokens::default()).await?;
    mock.push(reply(200, "not json").map_err(|_| "status")?);
    let error = transport
        .fetch("chat-1", None)
        .await
        .err()
        .ok_or("expected")?;
    assert_eq!(error.reason.as_deref(), Some("invalidResponse"));
    assert_eq!(
        map_transport_error(&error).code,
        ConnectorErrorCode::PlatformChanged
    );

    mock.push(reply(200, vec![b' '; MAX_RESPONSE_BYTES + 1]).map_err(|_| "status")?);
    let error = transport
        .fetch("chat-1", None)
        .await
        .err()
        .ok_or("expected")?;
    assert_eq!(error.reason.as_deref(), Some("invalidResponse"));
    Ok(())
}

#[tokio::test]
async fn a_dead_server_is_a_network_error_that_leaks_no_address_or_token() -> TestResult {
    let mut dead = HttpChatTransport::build(
        Url::parse("http://127.0.0.1:9/chat")?,
        false,
        Tokens::default(),
    )
    .map_err(|_| "could not build the transport")?;
    let error = dead.fetch("chat-1", None).await.err().ok_or("expected")?;
    assert_eq!(error.status, None);
    assert_eq!(
        map_transport_error(&error).code,
        ConnectorErrorCode::NetworkUnavailable
    );
    let shown = format!("{error:?} {dead:?}");
    assert!(!shown.contains("127.0.0.1") && !shown.contains("ya29"));
    Ok(())
}
