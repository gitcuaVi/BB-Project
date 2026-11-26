//! 15.02a/c exercises the actual Overlay bundle with Chromium and the Simulator CLI.
mod support;

use futures_util::{SinkExt, StreamExt};
use live_quiz_local_api::OverlayAssets;
use live_quiz_voice_runtime::{BreakerPolicy, ClipLibrary, FallbackSynthesizer};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Arc,
    time::Duration,
};
use support::*;
use tokio::{
    net::TcpStream,
    time::{Instant, sleep, timeout},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

struct BrowserProcess(Child);

impl Drop for BrowserProcess {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

struct Page {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    sequence: u32,
}

impl Page {
    async fn call(&mut self, method: &str, params: Value) -> TestResult<Value> {
        self.sequence += 1;
        let id = self.sequence;
        timeout(Duration::from_secs(5), async {
            self.socket
                .send(Message::text(
                    json!({"id": id, "method": method, "params": params}).to_string(),
                ))
                .await?;
            while let Some(frame) = self.socket.next().await {
                if let Message::Text(text) = frame? {
                    let reply: Value = serde_json::from_str(&text)?;
                    if reply["id"] == id {
                        if reply.get("error").is_some() {
                            return Err(format!("DevTools rejected {method}").into());
                        }
                        return Ok(reply["result"].clone());
                    }
                }
            }
            Err("Browser DevTools closed".into())
        })
        .await?
    }

    async fn evaluate(&mut self, expression: &str) -> TestResult<Value> {
        let response = self
            .call(
                "Runtime.evaluate",
                json!({"expression": expression, "returnByValue": true}),
            )
            .await?;
        if response.get("exceptionDetails").is_some() {
            return Err(
                format!("Chromium test expression raised an exception: {expression}").into(),
            );
        }
        Ok(response["result"]["value"].clone())
    }

    async fn wait_for(&mut self, expression: &str, context: &str) -> TestResult {
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if self.evaluate(expression).await? == true {
                return Ok(());
            }
            sleep(Duration::from_millis(50)).await;
        }
        Err(format!("Overlay did not render {context}").into())
    }
}

async fn open_browser(executable: &Path, profile: &Path) -> TestResult<(BrowserProcess, Page)> {
    let mut process = BrowserProcess(
        Command::new(executable)
            .args([
                "--headless",
                "--autoplay-policy=no-user-gesture-required",
                "--remote-debugging-port=0",
                "--no-first-run",
                "--disable-background-networking",
                "--no-proxy-server",
            ])
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("about:blank")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );
    let discovery = profile.join("DevToolsActivePort");
    let port = timeout(Duration::from_secs(15), async {
        loop {
            if let Some(port) = std::fs::read_to_string(&discovery)
                .ok()
                .and_then(|text| text.lines().next()?.parse::<u16>().ok())
            {
                return Ok(port);
            }
            if process.0.try_wait()?.is_some() {
                return Err(Box::<dyn std::error::Error>::from(
                    "Chromium exited before DevTools became available",
                ));
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await??;
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()?;
    let targets: Vec<Value> = serde_json::from_slice(
        &client
            .get(format!("http://127.0.0.1:{port}/json/list"))
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?,
    )?;
    let endpoint = targets
        .iter()
        .find(|target| target["type"] == "page")
        .and_then(|target| target["webSocketDebuggerUrl"].as_str())
        .ok_or("Missing Chromium page target")?;
    let endpoint = reqwest::Url::parse(endpoint)?;
    if endpoint.scheme() != "ws"
        || endpoint.host_str() != Some("127.0.0.1")
        || endpoint.port() != Some(port)
    {
        return Err("Unexpected Chromium DevTools address".into());
    }
    let (socket, _) = timeout(Duration::from_secs(5), connect_async(endpoint.as_str())).await??;
    Ok((
        process,
        Page {
            socket,
            sequence: 0,
        },
    ))
}

async fn wait_for_completion(database: &rusqlite::Connection, job_id: &str) -> TestResult {
    timeout(Duration::from_secs(15), async {
        loop {
            use rusqlite::OptionalExtension;
            let status: Option<String> = database
                .query_row(
                    "SELECT status FROM voice_jobs WHERE voice_job_id=?1",
                    [job_id],
                    |row| row.get(0),
                )
                .optional()?;
            match status.as_deref() {
                Some("completed") => return Ok(()),
                None | Some("queued") => sleep(Duration::from_millis(50)).await,
                Some(status) => return Err(format!("Browser voice job ended as {status}").into()),
            }
        }
    })
    .await
    .map_err(|_| format!("No playback completion ACK for {job_id}"))?
}

async fn send_simulated_answer(harness: &Harness, simulator: PathBuf) -> TestResult {
    let scenario = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/event-simulator/scenarios/overlay-winner.json");
    let base_url = format!("http://{}", harness.address);
    let control = harness.control.clone();
    let output = tokio::task::spawn_blocking(move || {
        Command::new(simulator)
            .args(["send", &base_url])
            .arg(scenario)
            .arg("fast")
            .env("LQS_CONTROL_TOKEN", control)
            .stdin(Stdio::null())
            .output()
    })
    .await??;
    assert!(
        output.status.success(),
        "Simulator exited with {}",
        output.status
    );
    let summary = String::from_utf8(output.stdout)?;
    assert!(
        summary
            .lines()
            .any(|line| line.trim() == "accepted/answer_buffered: 1"),
        "{summary}"
    );
    Ok(())
}

const INSTALL_OVERLAY_TRANSPORT_CONTROL: &str = r#"
(() => {
  let overlaySocket;
  let disconnected = false;
  window.WebSocket = class extends window.WebSocket {
    constructor(url, ...options) {
      super(url, ...options);
      if (new URL(url).pathname === '/ws/overlay') {
        overlaySocket = this;
        if (disconnected) this.close();
      }
    }
  };
  window.testOverlayTransport = {
    disconnect() {
      if (overlaySocket?.readyState !== WebSocket.OPEN) return false;
      disconnected = true;
      overlaySocket.close();
      return true;
    },
    restore() { disconnected = false; },
  };
})();
"#;

const WINNER_RENDERED: &str = concat!(
    "document.querySelector('.result__winner-name')?.textContent === 'Viewer 0' && ",
    "document.querySelector('.leaderboard__name')?.textContent === 'Viewer 0' && ",
    "Number(document.querySelector('.leaderboard__score')?.textContent.replaceAll('.', '')) > 0",
);

#[tokio::test]
#[ignore = "Requires Chromium, the Simulator CLI and the built Overlay bundle"]
async fn production_overlay_renders_simulated_winner_and_acknowledges_voice() -> TestResult {
    let executable = PathBuf::from(
        std::env::var_os("LQS_TEST_CHROMIUM")
            .ok_or("Set LQS_TEST_CHROMIUM to the Chromium executable")?,
    );
    let simulator = PathBuf::from(
        std::env::var_os("LQS_TEST_SIMULATOR")
            .ok_or("Set LQS_TEST_SIMULATOR to the Simulator executable")?,
    );
    let bundle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/overlay/dist");
    let directory = tempfile::tempdir()?;
    let provider = FallbackSynthesizer::new(
        None,
        ClipLibrary::chimes(),
        BreakerPolicy::default(),
        Arc::new(|| 0),
    );
    let harness = Harness::start_with_overlay(
        directory.path(),
        Arc::new(provider),
        OverlayAssets::load(&bundle)?,
    )
    .await?;
    let (browser, mut page) = open_browser(&executable, &directory.path().join("chromium")).await?;
    page.call("Page.enable", json!({})).await?;
    page.call(
        "Page.addScriptToEvaluateOnNewDocument",
        json!({"source": INSTALL_OVERLAY_TRANSPORT_CONTROL}),
    )
    .await?;
    let result = page.call("Page.navigate", json!({"url": format!("http://{}/overlay/?token={}&client=overlay-1", harness.address, harness.overlay)})).await?;
    assert!(
        result.get("errorText").is_none(),
        "Overlay navigation failed"
    );
    harness.command(start_session("session-1")).await?;
    harness
        .command(command(
            "round-1",
            "prepare_round",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    let round = json!({"round_id":"round-1"});
    harness
        .command(command(
            "start-1",
            "start_round",
            Some("session-1"),
            round.clone(),
        ))
        .await?;
    page.wait_for("document.querySelector('h1, h2')?.textContent?.length > 0 && !!document.querySelector('[role=timer]')", "the question and timer").await?;
    harness.clock.advance(3100);
    send_simulated_answer(&harness, simulator).await?;
    harness
        .until_accepted("close", |id| {
            command(id, "close_round", Some("session-1"), round.clone())
        })
        .await?;
    let database = rusqlite::Connection::open(directory.path().join("local.sqlite"))?;
    wait_for_completion(&database, "round-1").await?;
    page.wait_for(
        WINNER_RENDERED,
        "the simulated winner and leaderboard score",
    )
    .await?;
    let replay = harness
        .command(command(
            "replay-1",
            "replay_voice",
            Some("session-1"),
            round,
        ))
        .await?;
    assert_eq!(replay["outcome"], "accepted");
    wait_for_completion(&database, "replay-1").await?;
    page.call("Page.reload", json!({})).await?;
    page.wait_for(
        &format!("performance.getEntriesByType('navigation')[0]?.type === 'reload' && document.querySelector('.result__answer')?.textContent === 'LIGHTER' && ({WINNER_RENDERED})"),
        "the result after reload",
    )
    .await?;
    let score = page
        .evaluate("document.querySelector('.leaderboard__score')?.textContent")
        .await?;
    assert_eq!(
        page.evaluate("typeof window.testOverlayTransport").await?,
        "object"
    );
    assert_eq!(
        page.evaluate("window.testOverlayTransport.disconnect()")
            .await?,
        true
    );
    page.wait_for(
        &format!("!!document.querySelector('.overlay__banner') && ({WINNER_RENDERED})"),
        "the reconnect banner with the last winner and score",
    )
    .await?;
    let complete = harness
        .command(command(
            "complete",
            "complete_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(complete["outcome"], "accepted");
    assert_eq!(page.evaluate(WINNER_RENDERED).await?, true);
    page.evaluate("window.testOverlayTransport.restore()")
        .await?;
    page.wait_for(
        &format!("!document.querySelector('.overlay__banner') && !document.querySelector('.result__winner-name') && document.querySelector('.leaderboard__name')?.textContent === 'Viewer 0' && document.querySelector('.leaderboard__score')?.textContent === {score}"),
        "the completed session and unchanged score after reconnect",
    )
    .await?;
    drop(page);
    drop(browser);
    harness.shutdown().await?;
    Ok(())
}
