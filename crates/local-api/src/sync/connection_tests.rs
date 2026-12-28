//! Slow and silent clients over a real loopback socket (05.04).
//!
//! The clock is paused only while it is moved forward, so socket traffic always gets real time to
//! arrive and Tokio never skips a deadline by itself.
use super::{
    OverlayConnectionMonitor, StateStream, StateSyncApi, routes, stream::CLIENT_QUEUE,
    view::GameView,
};
use crate::{auth::LocalAuth, commands::RuntimeClock, voice::OverlayClientId};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// Real time for loopback traffic to reach the other side.
const SETTLE: Duration = Duration::from_millis(100);
const HELLO: &str = r#"{"schema_version":1,"message_type":"hello"}"#;
const READ_LIMIT: Duration = Duration::from_secs(5);

struct FixedClock;
impl RuntimeClock for FixedClock {
    fn monotonic_ms(&self) -> u64 {
        5_000
    }
    fn unix_millis(&self) -> u64 {
        1_794_657_600_000
    }
}

struct Server {
    stream: StateStream,
    monitor: OverlayConnectionMonitor,
    url: String,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    async fn start() -> TestResult<Self> {
        let client = OverlayClientId::new("obs-main")?;
        let (auth, _) = LocalAuth::generate()?;
        let token = auth.issue_overlay(client.clone())?;
        let stream = StateStream::with_id("stream-test".into(), Arc::new(FixedClock));
        let monitor = OverlayConnectionMonitor::new(client);
        let api = StateSyncApi::new(auth, stream.clone()).with_overlay_monitor(monitor.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!(
            "ws://{}/ws/overlay?token={}",
            listener.local_addr()?,
            token.expose()
        );
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, routes(Some(api))).await;
        });
        Ok(Self {
            stream,
            monitor,
            url,
            task,
        })
    }

    /// Opens a socket and completes the handshake.
    async fn connect(&self) -> TestResult<Socket> {
        let (mut socket, _) = connect_async(&self.url).await?;
        socket.send(Message::text(HELLO)).await?;
        assert_eq!(next_state(&mut socket).await?["message_type"], "snapshot");
        tokio::time::sleep(SETTLE).await;
        assert!(self.monitor.is_connected());
        Ok(socket)
    }

    fn publish(&self, session: usize) {
        self.stream.publish(GameView {
            session: json!({"session_id": format!("session-{session}")}),
            ..GameView::empty()
        });
    }
}

async fn next_state(socket: &mut Socket) -> TestResult<Value> {
    loop {
        let frame = tokio::time::timeout(READ_LIMIT, socket.next())
            .await?
            .ok_or("socket closed")??;
        if let Message::Text(text) = frame {
            return Ok(serde_json::from_str(text.as_str())?);
        }
    }
}

/// Moves the clock forward, then gives the server and the socket real time to react.
async fn pass(duration: Duration) {
    tokio::time::pause();
    tokio::time::advance(duration).await;
    tokio::time::resume();
    tokio::time::sleep(SETTLE).await;
}

#[tokio::test]
async fn a_client_that_falls_behind_gets_one_snapshot_and_then_only_newer_deltas() -> TestResult {
    let server = Server::start().await?;
    let mut socket = server.connect().await?;

    // The test runtime has one thread and this loop never yields, so the queue must overflow.
    let published = CLIENT_QUEUE + 50;
    for session in 0..published {
        server.publish(session);
    }
    let snapshot = next_state(&mut socket).await?;
    assert_eq!(snapshot["message_type"], "snapshot");
    assert_eq!(snapshot["sequence_number"], published);
    assert_eq!(
        snapshot["session"]["session_id"],
        format!("session-{}", published - 1)
    );

    server.publish(published);
    let delta = next_state(&mut socket).await?;
    assert_eq!(delta["message_type"], "delta");
    assert_eq!(delta["sequence_number"], published + 1);
    Ok(())
}

#[tokio::test]
async fn a_silent_client_is_closed_after_45_seconds() -> TestResult {
    let server = Server::start().await?;
    let mut socket = server.connect().await?;
    // The last sign of life falls between two pings; the limit counts from it, not from a ping.
    pass(Duration::from_secs(5)).await;
    socket.send(Message::text(HELLO)).await?;
    assert_eq!(next_state(&mut socket).await?["message_type"], "snapshot");

    // Not polled from here on, so it answers no ping: a Browser Source that froze.
    pass(Duration::from_secs(43)).await;
    assert!(server.monitor.is_connected(), "closed too early");
    pass(Duration::from_secs(3)).await;
    assert!(!server.monitor.is_connected(), "still counted as connected");
    drop(socket);
    Ok(())
}
#[tokio::test]
async fn a_quiet_client_that_answers_pings_stays_connected() -> TestResult {
    let server = Server::start().await?;
    let mut socket = server.connect().await?;
    for _ in 0..6 {
        pass(Duration::from_secs(15)).await;
        // Reading the ping also sends the pong.
        let frame = tokio::time::timeout(READ_LIMIT, socket.next())
            .await?
            .ok_or("socket closed")??;
        assert!(matches!(frame, Message::Ping(_)), "{frame:?}");
        socket.flush().await?;
        tokio::time::sleep(SETTLE).await;
    }
    server.publish(0);
    assert_eq!(next_state(&mut socket).await?["sequence_number"], 1);
    assert!(server.monitor.is_connected());
    Ok(())
}
