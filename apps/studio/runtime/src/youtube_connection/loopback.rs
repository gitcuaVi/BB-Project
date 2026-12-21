//! One-shot loopback listener for the OAuth redirect (ADR 0054).
//!
//! It accepts connections on 127.0.0.1 until a request carries the `state` of the pending
//! sign-in, the person denies access, the deadline passes or the sign-in is cancelled. Any other
//! request (a favicon fetch, a port scan, a forged redirect) gets a 400 and is ignored.

use super::YoutubeError;
use live_quiz_connector_youtube::oauth::{AuthorizationCode, OAuthError, PendingAuthorization};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::watch,
    task::JoinSet,
    time::{sleep, timeout},
};

const MAX_REQUEST_HEAD_BYTES: usize = 8 * 1024;
const READ_CHUNK_BYTES: usize = 1024;
const CONNECTION_DEADLINE: Duration = Duration::from_secs(2);
const MAX_OPEN_CONNECTIONS: usize = 8;
const HEAD_END: &[u8] = b"\r\n\r\n";

const CONNECTED_PAGE: &str = "<!doctype html><html lang=\"vi\"><meta charset=\"utf-8\"><title>Live Quiz Studio</title><p>Đã kết nối YouTube. Bạn có thể đóng tab này và quay lại Live Quiz Studio.</p></html>";
const DENIED_PAGE: &str = "<!doctype html><html lang=\"vi\"><meta charset=\"utf-8\"><title>Live Quiz Studio</title><p>Bạn đã từ chối quyền truy cập. Quay lại Live Quiz Studio nếu muốn thử lại.</p></html>";
const REJECTED_PAGE: &str = "<!doctype html><html lang=\"vi\"><meta charset=\"utf-8\"><title>Live Quiz Studio</title><p>Yêu cầu không hợp lệ.</p></html>";

/// Binds an ephemeral port on the loopback interface only.
pub(super) async fn bind() -> Result<(TcpListener, u16), YoutubeError> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|_| YoutubeError::Listener)?;
    let port = listener
        .local_addr()
        .map_err(|_| YoutubeError::Listener)?
        .port();
    Ok((listener, port))
}

enum Handled {
    Code(AuthorizationCode),
    Denied,
    Ignored,
}

/// A connection whose request head has been read (or has failed to arrive in time).
type ReadConnection = (TcpStream, Option<(String, String)>);

/// Waits for the redirect of `pending`. `cancel` fires when its value changes.
///
/// Each connection is read on its own task, so an idle socket (a browser preconnect or a local
/// process holding the port) never delays the deadline, Cancel or the real redirect.
pub(super) async fn await_code(
    listener: &TcpListener,
    pending: &PendingAuthorization,
    deadline: Duration,
    cancel: &mut watch::Receiver<u64>,
) -> Result<AuthorizationCode, YoutubeError> {
    let expiry = sleep(deadline);
    tokio::pin!(expiry);
    let mut readers: JoinSet<ReadConnection> = JoinSet::new();
    loop {
        tokio::select! {
            () = &mut expiry => return Err(YoutubeError::TimedOut),
            // A dropped sender also ends the wait: nothing can cancel it any more.
            _ = cancel.changed() => return Err(YoutubeError::Cancelled),
            accepted = listener.accept(), if readers.len() < MAX_OPEN_CONNECTIONS => {
                let (mut stream, _) = accepted.map_err(|_| YoutubeError::Listener)?;
                readers.spawn(async move {
                    let request = timeout(CONNECTION_DEADLINE, read_request(&mut stream))
                        .await
                        .ok()
                        .flatten();
                    (stream, request)
                });
            }
            Some(joined) = readers.join_next() => {
                // A reader only fails if it panicked; there is nothing to answer then.
                let Ok((stream, request)) = joined else { continue };
                match handle(stream, request, pending).await {
                    Handled::Code(code) => return Ok(code),
                    Handled::Denied => return Err(YoutubeError::Oauth(OAuthError::Denied)),
                    Handled::Ignored => {}
                }
            }
        }
    }
}

async fn handle(
    mut stream: TcpStream,
    request: Option<(String, String)>,
    pending: &PendingAuthorization,
) -> Handled {
    let Some((method, target)) = request else {
        respond(&mut stream, "400 Bad Request", REJECTED_PAGE).await;
        return Handled::Ignored;
    };
    if method != "GET" {
        respond(&mut stream, "405 Method Not Allowed", REJECTED_PAGE).await;
        return Handled::Ignored;
    }
    match pending.accept_callback(&target) {
        Ok(code) => {
            respond(&mut stream, "200 OK", CONNECTED_PAGE).await;
            Handled::Code(code)
        }
        Err(OAuthError::Denied) => {
            respond(&mut stream, "200 OK", DENIED_PAGE).await;
            Handled::Denied
        }
        Err(_) => {
            respond(&mut stream, "400 Bad Request", REJECTED_PAGE).await;
            Handled::Ignored
        }
    }
}

/// Reads the request head and returns `(method, request-target)` of a well-formed request line.
async fn read_request(stream: &mut TcpStream) -> Option<(String, String)> {
    let mut head = Vec::with_capacity(READ_CHUNK_BYTES);
    let mut chunk = [0_u8; READ_CHUNK_BYTES];
    while !head
        .windows(HEAD_END.len())
        .any(|window| window == HEAD_END)
    {
        if head.len() >= MAX_REQUEST_HEAD_BYTES {
            return None;
        }
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 {
            return None;
        }
        head.extend_from_slice(&chunk[..read]);
    }
    let line_end = head.windows(2).position(|window| window == b"\r\n")?;
    let line = std::str::from_utf8(&head[..line_end]).ok()?;
    let mut parts = line.split(' ');
    let (method, target, version) = (parts.next()?, parts.next()?, parts.next()?);
    let is_well_formed = parts.next().is_none() && version.starts_with("HTTP/1.");
    is_well_formed.then(|| (method.to_owned(), target.to_owned()))
}

/// Best effort: the browser may already have gone away and there is nobody to tell.
async fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let message = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    if stream.write_all(message.as_bytes()).await.is_ok() {
        let _ = stream.shutdown().await;
    }
}
