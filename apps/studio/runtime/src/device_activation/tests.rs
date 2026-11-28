use super::*;
use axum::{Router, body::Body, routing::post};
use std::{error::Error, path::Path};
use tokio::{net::TcpListener, task::JoinHandle};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn fixture(path: &str) -> TestResult<serde_json::Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../contracts/fixtures")
        .join(path);
    let envelope: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
    Ok(envelope["message"].clone())
}

#[test]
fn activation_request_matches_the_windows_fixture() -> TestResult {
    let expected = fixture("device-activation-request/valid/windows-device.json")?;
    let request = ActivationRequest::new(
        expected["activation_code"]
            .as_str()
            .ok_or("activation code")?,
        expected["device_name"].as_str().ok_or("device name")?,
        expected["studio_version"].as_str().ok_or("version")?,
    )?;
    assert_eq!(serde_json::to_value(request)?, expected);
    assert!(matches!(
        ActivationRequest::new("abcd-2345", "Studio", "1.2.3"),
        Err(ActivationError::InvalidCode)
    ));
    assert!(matches!(
        ActivationRequest::new("ABCD-2345", " ", "1.2.3"),
        Err(ActivationError::InvalidDeviceName)
    ));
    assert!(matches!(
        ActivationRequest::new("ABCD-2345", "Studio", "1.02.3"),
        Err(ActivationError::InvalidStudioVersion)
    ));
    Ok(())
}

#[test]
fn validates_token_fixtures_and_redacts_debug() -> TestResult {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../contracts/fixtures/device-token-response");
    for (folder, expected_valid) in [("valid", true), ("invalid", false)] {
        for entry in std::fs::read_dir(fixtures.join(folder))? {
            let entry = entry?;
            let envelope: serde_json::Value =
                serde_json::from_slice(&std::fs::read(entry.path())?)?;
            let message = &envelope["message"];
            let result = DeviceCredentials::parse(&serde_json::to_vec(message)?);
            assert_eq!(result.is_ok(), expected_valid, "{:?}", entry.file_name());
            if let Ok(credentials) = result {
                let debug = format!("{credentials:?}");
                assert!(!debug.contains(credentials.expose_access_token()));
                assert!(!debug.contains(credentials.expose_refresh_token()));
            }
        }
    }
    Ok(())
}

#[test]
fn vault_bytes_round_trip_and_are_revalidated() -> TestResult {
    let message = fixture("device-token-response/valid/studio-scopes.json")?;
    let credentials = DeviceCredentials::parse(&serde_json::to_vec(&message)?)?;

    let restored = DeviceCredentials::from_vault_bytes(&credentials.to_vault_bytes()?)?;
    assert_eq!(restored.device_id(), credentials.device_id());
    assert!(restored.expose_access_token() == credentials.expose_access_token());
    assert!(restored.expose_refresh_token() == credentials.expose_refresh_token());
    assert_eq!(restored.scopes(), credentials.scopes());
    assert_eq!(
        restored.refresh_token_expires_at(),
        credentials.refresh_token_expires_at()
    );

    let mut tampered = message.clone();
    tampered["token_type"] = "Basic".into();
    assert!(matches!(
        DeviceCredentials::from_vault_bytes(&serde_json::to_vec(&tampered)?),
        Err(ActivationError::InvalidResponse)
    ));
    assert!(matches!(
        DeviceCredentials::from_vault_bytes(&vec![b' '; MAX_RESPONSE_BYTES + 1]),
        Err(ActivationError::InvalidResponse)
    ));
    Ok(())
}

#[test]
fn accepts_only_an_https_origin() -> TestResult {
    DeviceActivationClient::new("https://cloud.example.test:8443")?;
    for value in [
        "http://cloud.example.test",
        "https://user:password@cloud.example.test",
        "https://cloud.example.test/path",
        "https://cloud.example.test/?key=value",
        "https://cloud.example.test/#fragment",
    ] {
        assert!(matches!(
            DeviceActivationClient::new(value),
            Err(ActivationError::InvalidCloudOrigin)
        ));
    }
    Ok(())
}

struct CloudFixture(JoinHandle<()>);
impl Drop for CloudFixture {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn serve(router: Router) -> TestResult<(DeviceActivationClient, CloudFixture)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let origin = Url::parse(&format!("http://{}", listener.local_addr()?))?;
    let server = tokio::spawn(async move {
        assert!(axum::serve(listener, router).await.is_ok());
    });
    Ok((
        DeviceActivationClient::for_origin(origin)?,
        CloudFixture(server),
    ))
}

#[tokio::test]
async fn posts_only_the_activation_contract() -> TestResult {
    let expected = fixture("device-activation-request/valid/windows-device.json")?;
    let response = fixture("device-token-response/valid/studio-scopes.json")?;
    let called = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let observed = called.clone();
    let expected_body = expected.clone();
    let router = Router::new().route(
        ACTIVATION_PATH,
        post(
            move |headers: axum::http::HeaderMap,
                  axum::Json(body): axum::Json<serde_json::Value>| async move {
                assert!(!headers.contains_key(header::AUTHORIZATION));
                assert_eq!(body, expected_body);
                observed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                (StatusCode::CREATED, axum::Json(response))
            },
        ),
    );
    let (client, _server) = serve(router).await?;
    let result = client
        .activate(
            expected["activation_code"]
                .as_str()
                .ok_or("activation code")?,
            expected["device_name"].as_str().ok_or("device name")?,
            expected["studio_version"].as_str().ok_or("version")?,
        )
        .await?;
    assert_eq!(result.device_id(), "device-0001");
    assert_eq!(
        result.scopes(),
        [
            DeviceScope::SyncRead,
            DeviceScope::PackageDownload,
            DeviceScope::SummaryWrite
        ]
    );
    assert_eq!(called.load(std::sync::atomic::Ordering::Relaxed), 1);
    Ok(())
}

#[tokio::test]
async fn redirects_and_oversized_responses_are_rejected() -> TestResult {
    let redirect = Router::new()
        .route(
            ACTIVATION_PATH,
            post(|| async {
                (
                    StatusCode::TEMPORARY_REDIRECT,
                    [(header::LOCATION, "/redirect-target")],
                )
            }),
        )
        .route("/redirect-target", post(|| async { StatusCode::OK }));
    let (client, _server) = serve(redirect).await?;
    assert!(matches!(
        client.activate("ABCD-2345", "Studio", "1.2.3").await,
        Err(ActivationError::UnexpectedStatus { status: 307 })
    ));

    let oversized = Router::new().route(
        ACTIVATION_PATH,
        post(|| async {
            let chunks = [
                Ok::<_, std::io::Error>(vec![b'x'; MAX_RESPONSE_BYTES]),
                Ok(vec![b'x']),
            ];
            (
                StatusCode::CREATED,
                [(header::CONTENT_TYPE, "application/json")],
                Body::from_stream(futures_util::stream::iter(chunks)),
            )
        }),
    );
    let (client, _server) = serve(oversized).await?;
    assert!(matches!(
        client.activate("ABCD-2345", "Studio", "1.2.3").await,
        Err(ActivationError::InvalidResponse)
    ));
    Ok(())
}

#[tokio::test]
async fn decodes_rate_limit_without_exposing_server_text() -> TestResult {
    let mut response = fixture("cloud-api-error/valid/rate-limited.json")?;
    response["error"]["message"] = "not retained by Studio".into();
    let router = Router::new().route(
        ACTIVATION_PATH,
        post(|| async move { (StatusCode::TOO_MANY_REQUESTS, axum::Json(response)) }),
    );
    let (client, _server) = serve(router).await?;
    let result = client.activate("ABCD-2345", "Studio", "1.2.3").await;
    assert!(
        matches!(result, Err(ActivationError::RateLimited { retry_after }) if retry_after == Duration::from_secs(30))
    );
    assert!(!format!("{result:?}").contains("not retained by Studio"));
    Ok(())
}

#[tokio::test]
async fn refresh_posts_contract_and_accepts_rotated_tokens_for_same_device() -> TestResult {
    let expected = fixture("token-refresh-request/valid/refresh.json")?;
    let mut issued = fixture("device-token-response/valid/studio-scopes.json")?;
    let current = DeviceCredentials::parse(&serde_json::to_vec(&issued)?)?;
    issued["access_token"] = "rotated-access-token-00000000000000000000".into();
    issued["refresh_token"] = "rotated-refresh-token-0000000000000000000".into();
    let body = issued.clone();
    let router = Router::new().route(
        REFRESH_PATH,
        post(
            move |headers: axum::http::HeaderMap,
                  axum::Json(request): axum::Json<serde_json::Value>| async move {
                assert!(!headers.contains_key(header::AUTHORIZATION));
                assert_eq!(request, expected);
                axum::Json(body)
            },
        ),
    );
    let (client, _server) = serve(router).await?;
    let rotated = client.refresh(&current).await?;
    assert_eq!(rotated.device_id(), current.device_id());
    assert!(rotated.expose_access_token() == issued["access_token"]);
    assert!(rotated.expose_refresh_token() == issued["refresh_token"]);
    Ok(())
}

#[tokio::test]
async fn refresh_rejects_wrong_device_or_reused_token() -> TestResult {
    let current = fixture("device-token-response/valid/studio-scopes.json")?;
    let credentials = DeviceCredentials::parse(&serde_json::to_vec(&current)?)?;
    for (device, refresh) in [
        (
            "another-device",
            "rotated-refresh-token-0000000000000000000",
        ),
        (credentials.device_id(), credentials.expose_refresh_token()),
    ] {
        let mut issued = current.clone();
        issued["device_id"] = device.into();
        issued["access_token"] = "rotated-access-token-00000000000000000000".into();
        issued["refresh_token"] = refresh.into();
        let (client, _server) = serve(Router::new().route(
            REFRESH_PATH,
            post(move || async move { axum::Json(issued) }),
        ))
        .await?;
        assert!(matches!(
            client.refresh(&credentials).await,
            Err(RefreshError::Uncertain)
        ));
    }
    Ok(())
}

#[tokio::test]
async fn refresh_classifies_rejected_tokens_and_rate_limit() -> TestResult {
    let current = fixture("device-token-response/valid/studio-scopes.json")?;
    let credentials = DeviceCredentials::parse(&serde_json::to_vec(&current)?)?;
    for (code, error) in [
        ("device_revoked", RefreshError::DeviceRevoked),
        ("invalid_token", RefreshError::InvalidToken),
        ("token_expired", RefreshError::TokenExpired),
    ] {
        let mut body = fixture("cloud-api-error/valid/device-revoked.json")?;
        body["error"]["code"] = code.into();
        let (client, _server) = serve(Router::new().route(
            REFRESH_PATH,
            post(move || async move { (StatusCode::UNAUTHORIZED, axum::Json(body)) }),
        ))
        .await?;
        assert!(matches!(client.refresh(&credentials).await, Err(actual) if actual == error));
    }
    let limit = fixture("cloud-api-error/valid/rate-limited.json")?;
    let (client, _server) = serve(Router::new().route(
        REFRESH_PATH,
        post(move || async move { (StatusCode::TOO_MANY_REQUESTS, axum::Json(limit)) }),
    ))
    .await?;
    assert!(
        matches!(client.refresh(&credentials).await, Err(RefreshError::RateLimited { retry_after }) if retry_after == Duration::from_secs(30))
    );
    Ok(())
}

#[tokio::test]
async fn refresh_does_not_resend_after_response_is_lost() -> TestResult {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let current = fixture("device-token-response/valid/studio-scopes.json")?;
    let credentials = DeviceCredentials::parse(&serde_json::to_vec(&current)?)?;
    let attempts = Arc::new(AtomicUsize::new(0));
    let observed = attempts.clone();
    let (client, _server) = serve(Router::new().route(
        REFRESH_PATH,
        post(move || async move {
            observed.fetch_add(1, Ordering::Relaxed);
            let chunks = [Err::<Vec<u8>, _>(std::io::Error::other(
                "test response interrupted",
            ))];
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                Body::from_stream(futures_util::stream::iter(chunks)),
            )
        }),
    ))
    .await?;
    assert!(matches!(
        client.refresh(&credentials).await,
        Err(RefreshError::Uncertain)
    ));
    assert_eq!(attempts.load(Ordering::Relaxed), 1);
    Ok(())
}
