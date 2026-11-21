use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

async fn upstream(
    response: Vec<u8>,
) -> TestResult<(
    reqwest::Url,
    tokio::task::JoinHandle<std::io::Result<Vec<u8>>>,
)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await?;
        let mut request = vec![0; 4096];
        let count = stream.read(&mut request).await?;
        request.truncate(count);
        stream.write_all(&response).await?;
        Ok(request)
    });
    Ok((
        reqwest::Url::parse(&format!("http://{address}/avatar"))?,
        task,
    ))
}
fn client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(1))
        .build()
}

#[tokio::test]
async fn fixture_http_download_is_bounded_and_sends_no_local_credentials() -> TestResult {
    let png = image_bytes(image::ImageFormat::Png, 2, 2)?;
    let mut response=format!("HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",png.len()).into_bytes();
    response.extend_from_slice(&png);
    let (url, server) = upstream(response).await?;
    let encoded = network::download(&client()?, &url).await?;
    assert_eq!(encoded.bytes, png);
    let request = String::from_utf8(server.await??)?.to_ascii_lowercase();
    for header in ["authorization:", "cookie:", "referer:"] {
        assert!(!request.contains(header));
    }
    Ok(())
}
#[tokio::test]
async fn redirect_and_oversized_content_length_are_rejected_without_following() -> TestResult {
    for response in [
        b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1/private\r\nContent-Length: 0\r\n\r\n"
            .to_vec(),
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n",
            MAX_INPUT_BYTES + 1
        )
        .into_bytes(),
    ] {
        let (url, server) = upstream(response).await?;
        assert!(network::download(&client()?, &url).await.is_err());
        server.await??;
    }
    Ok(())
}
#[tokio::test]
async fn chunked_body_limit_and_non_raster_content_type_are_rejected() -> TestResult {
    let mut response =
        b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nTransfer-Encoding: chunked\r\n\r\n"
            .to_vec();
    response.extend_from_slice(format!("{:x}\r\n", MAX_INPUT_BYTES + 1).as_bytes());
    response.extend(vec![0; MAX_INPUT_BYTES + 1]);
    response.extend_from_slice(b"\r\n0\r\n\r\n");
    let (url, server) = upstream(response).await?;
    assert!(matches!(
        network::download(&client()?, &url).await,
        Err(AvatarError::TooLarge)
    ));
    match server.await? {
        Ok(_) => {}
        // The bounded client may close while the fixture is still writing its oversized body.
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::BrokenPipe
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::ConnectionAborted
            ) => {}
        Err(error) => return Err(error.into()),
    }
    let (url, server) = upstream(
        b"HTTP/1.1 200 OK\r\nContent-Type: image/svg+xml\r\nContent-Length: 6\r\n\r\n<svg/>"
            .to_vec(),
    )
    .await?;
    assert!(matches!(
        network::download(&client()?, &url).await,
        Err(AvatarError::ContentType)
    ));
    server.await??;
    Ok(())
}
#[tokio::test]
async fn avatar_route_returns_sanitized_png_and_cache_preserves_success() -> TestResult {
    let directory = tempfile::tempdir()?;
    std::fs::write(
        directory.path().join("index.html"),
        format!("<meta content=\"{}\">", crate::OVERLAY_CSP),
    )?;
    let (proxy, fetcher) = proxy(false)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let router = crate::routes::router_with_avatar(
        crate::OverlayAssets::load(directory.path())?,
        crate::Readiness::default(),
        address.port(),
        proxy,
        Default::default(),
    );
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        axum::serve(listener, router)
            .with_graceful_shutdown(async {
                let _ = receiver.await;
            })
            .await
    });
    let client = client()?;
    for _ in 0..2 {
        let response = client
            .get(format!("http://{address}/avatar"))
            .query(&[("src", "https://avatars.example.com/a.png")])
            .send()
            .await?;
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "image/png");
        assert_eq!(response.headers()["x-content-type-options"], "nosniff");
        assert_eq!(
            image::guess_format(&response.bytes().await?)?,
            image::ImageFormat::Png
        );
    }
    assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);
    sender.send(()).map_err(|_| "shutdown")?;
    server.await??;
    Ok(())
}
