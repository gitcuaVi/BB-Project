mod support;

use live_quiz_obs_integration::{ObsClient, ObsEndpoint, ObsError, ObsPassword};
use std::time::Duration;
use support::{TestResult, start};

const TIMEOUT: Duration = Duration::from_secs(3);

fn endpoint(port: u16) -> ObsEndpoint {
    ObsEndpoint::loopback(port)
}

#[tokio::test]
async fn connects_without_a_password_and_reads_version_and_scene() -> TestResult {
    let obs = start(None).await?;
    let client = ObsClient::connect(&endpoint(obs.port), None, TIMEOUT).await?;
    let version = client.version().await?;
    assert_eq!(version.websocket, "5.5.0");
    assert_eq!(client.current_scene().await?, "Live Quiz");
    // Event xen kẽ giữa các request không làm lệch phản hồi.
    client.set_current_scene("Intermission").await?;
    assert_eq!(client.current_scene().await?, "Intermission");
    Ok(())
}

#[tokio::test]
async fn authenticates_with_the_challenge_response() -> TestResult {
    let obs = start(Some("correct horse")).await?;
    let password = ObsPassword::new("correct horse")?;
    let client = ObsClient::connect(&endpoint(obs.port), Some(&password), TIMEOUT).await?;
    assert_eq!(client.current_scene().await?, "Live Quiz");
    Ok(())
}

#[tokio::test]
async fn reports_missing_and_wrong_passwords_distinctly() -> TestResult {
    let obs = start(Some("correct horse")).await?;
    assert_eq!(
        ObsClient::connect(&endpoint(obs.port), None, TIMEOUT)
            .await
            .map(|_| ())
            .err(),
        Some(ObsError::AuthRequired)
    );
    let wrong = ObsPassword::new("battery staple")?;
    assert_eq!(
        ObsClient::connect(&endpoint(obs.port), Some(&wrong), TIMEOUT)
            .await
            .map(|_| ())
            .err(),
        Some(ObsError::AuthFailed)
    );
    Ok(())
}

#[tokio::test]
async fn an_obs_that_is_not_running_is_unreachable() -> TestResult {
    let port = {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        listener.local_addr()?.port()
    };
    assert_eq!(
        ObsClient::connect(&endpoint(port), None, TIMEOUT)
            .await
            .map(|_| ())
            .err(),
        Some(ObsError::Unreachable)
    );
    Ok(())
}

#[tokio::test]
async fn toggles_a_source_and_rejects_unknown_ones_with_the_obs_code() -> TestResult {
    let obs = start(None).await?;
    obs.state()
        .items
        .insert(("Live Quiz".into(), "Overlay".into()), (7, true));
    let client = ObsClient::connect(&endpoint(obs.port), None, TIMEOUT).await?;
    client
        .set_source_visible("Live Quiz", "Overlay", false)
        .await?;
    assert_eq!(
        obs.state()
            .items
            .get(&("Live Quiz".into(), "Overlay".into())),
        Some(&(7, false))
    );
    assert_eq!(
        client
            .set_source_visible("Live Quiz", "Missing", true)
            .await
            .err(),
        Some(ObsError::Rejected { code: 600 })
    );
    Ok(())
}

#[tokio::test]
async fn volume_round_trips_and_invalid_input_never_reaches_obs() -> TestResult {
    let obs = start(None).await?;
    obs.state().volumes.insert("Music".into(), -12.5);
    let client = ObsClient::connect(&endpoint(obs.port), None, TIMEOUT).await?;
    assert_eq!(client.input_volume_db("Music").await?, -12.5);
    client.set_input_volume_db("Music", -30.0).await?;
    assert_eq!(client.input_volume_db("Music").await?, -30.0);
    let before = obs.state().requests.len();
    for db in [f64::NAN, f64::INFINITY, -101.0, 27.0] {
        assert_eq!(
            client.set_input_volume_db("Music", db).await.err(),
            Some(ObsError::InvalidConfiguration)
        );
    }
    assert_eq!(
        client.set_input_volume_db("", -5.0).await.err(),
        Some(ObsError::InvalidConfiguration)
    );
    assert_eq!(obs.state().requests.len(), before);
    Ok(())
}

#[tokio::test]
async fn a_hung_obs_times_out_and_the_next_request_still_matches_its_own_reply() -> TestResult {
    let obs = start(None).await?;
    obs.state().volumes.insert("Music".into(), -10.0);
    let client = ObsClient::connect(&endpoint(obs.port), None, Duration::from_millis(300)).await?;
    obs.state().hang_on_get_volume = true;
    assert_eq!(
        client.input_volume_db("Music").await.err(),
        Some(ObsError::Timeout)
    );
    obs.state().hang_on_get_volume = false;
    assert_eq!(client.current_scene().await?, "Live Quiz");
    Ok(())
}

#[tokio::test]
async fn exposes_no_way_to_start_or_stop_streaming() -> TestResult {
    let obs = start(None).await?;
    let client = ObsClient::connect(&endpoint(obs.port), None, TIMEOUT).await?;
    client.version().await?;
    client.current_scene().await?;
    let sent = obs.state().requests.clone();
    assert!(
        sent.iter()
            .all(|kind| !kind.contains("Stream") && !kind.contains("Record")),
        "{sent:?}"
    );
    Ok(())
}
