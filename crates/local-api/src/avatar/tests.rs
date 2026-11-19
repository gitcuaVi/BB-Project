mod transport;
use super::*;
use network::{AvatarFetcher, EncodedAvatar, FetchFuture};
use std::sync::atomic::{AtomicUsize, Ordering};
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
fn image_bytes(format: image::ImageFormat, width: u32, height: u32) -> TestResult<Vec<u8>> {
    let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        width,
        height,
        image::Rgb([20, 80, 160]),
    ));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, format)?;
    Ok(bytes.into_inner())
}
struct FixtureFetcher {
    bytes: Vec<u8>,
    calls: AtomicUsize,
    fail: bool,
}
impl AvatarFetcher for FixtureFetcher {
    fn fetch<'a>(&'a self, _url: &'a reqwest::Url) -> FetchFuture<'a> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail {
                return Err(AvatarError::UpstreamStatus);
            }
            Ok(EncodedAvatar {
                mime: "image/png".into(),
                bytes: self.bytes.clone(),
            })
        })
    }
}
fn proxy(fail: bool) -> TestResult<(AvatarProxy, Arc<FixtureFetcher>)> {
    let fetcher = Arc::new(FixtureFetcher {
        bytes: image_bytes(image::ImageFormat::Png, 2, 2)?,
        calls: AtomicUsize::new(0),
        fail,
    });
    let proxy = AvatarProxy {
        fetcher: fetcher.clone(),
        ..AvatarProxy::default()
    };
    Ok((proxy, fetcher))
}

#[test]
fn url_policy_rejects_credentials_local_aliases_non_https_ports_fragments_and_oversize()
-> TestResult {
    for url in [
        "http://avatars.example.com/a",
        "file:///etc/passwd",
        "https://user:secret@avatars.example.com/a",
        "https://avatars.example.com:8443/a",
        "https://localhost/a",
        "https://x.local/a",
        "https://avatars.example.com/a#fragment",
        "https://127.0.0.1/a",
        "https://2130706433/a",
        "https://0x7f000001/a",
        "https://[::1]/a",
        "https://host.invalid/a",
    ] {
        assert!(policy::source_url(url).is_err(), "{url}");
    }
    assert!(
        policy::source_url(&format!("https://avatars.example.com/{}", "a".repeat(2048))).is_err()
    );
    assert!(policy::source_url("https://avatars.example.com/a.png?size=64").is_ok());
    Ok(())
}
#[test]
fn ssrf_policy_blocks_non_public_ipv4_ipv6_and_mixed_dns_answers() -> TestResult {
    for ip in [
        "0.0.0.0",
        "10.1.2.3",
        "127.0.0.1",
        "169.254.169.254",
        "172.31.0.1",
        "192.168.0.1",
        "100.64.0.1",
        "192.0.2.1",
        "198.18.0.1",
        "198.51.100.1",
        "203.0.113.1",
        "224.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "::ffff:8.8.8.8",
        "64:ff9b::a00:1",
        "fe80::1",
        "fc00::1",
        "2001:db8::1",
        "2002:808:808::1",
        "3fff::1",
    ] {
        assert!(!policy::public_address(ip.parse()?), "{ip}");
    }
    for ip in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111"] {
        assert!(policy::public_address(ip.parse()?));
    }
    assert!(
        policy::checked_addresses(vec!["8.8.8.8:443".parse()?, "127.0.0.1:443".parse()?]).is_err()
    );
    assert!(policy::checked_addresses(vec![]).is_err());
    assert!(policy::checked_addresses(vec!["8.8.8.8:443".parse()?; 33]).is_err());
    Ok(())
}
#[test]
fn supported_rasters_decode_and_reencode_to_static_png() -> TestResult {
    for (mime, format) in [
        ("image/png", image::ImageFormat::Png),
        ("image/jpeg", image::ImageFormat::Jpeg),
        ("image/webp", image::ImageFormat::WebP),
    ] {
        let bytes = raster::normalize(EncodedAvatar {
            mime: mime.into(),
            bytes: image_bytes(format, 2, 3)?,
        })?;
        assert_eq!(image::guess_format(&bytes)?, image::ImageFormat::Png);
        let decoded = image::load_from_memory(&bytes)?;
        assert_eq!((decoded.width(), decoded.height()), (2, 3));
    }
    Ok(())
}
#[test]
fn invalid_svg_mime_spoofed_large_and_excessive_dimensions_are_rejected() -> TestResult {
    assert!(
        raster::normalize(EncodedAvatar {
            mime: "image/svg+xml".into(),
            bytes: b"<svg/>".to_vec()
        })
        .is_err()
    );
    assert!(
        raster::normalize(EncodedAvatar {
            mime: "image/png".into(),
            bytes: b"not a png".to_vec()
        })
        .is_err()
    );
    assert!(
        raster::normalize(EncodedAvatar {
            mime: "image/jpeg".into(),
            bytes: image_bytes(image::ImageFormat::Png, 2, 2)?
        })
        .is_err()
    );
    assert!(
        raster::normalize(EncodedAvatar {
            mime: "image/png".into(),
            bytes: vec![0; MAX_INPUT_BYTES + 1]
        })
        .is_err()
    );
    assert!(
        raster::normalize(EncodedAvatar {
            mime: "image/png".into(),
            bytes: image_bytes(image::ImageFormat::Png, 513, 2)?
        })
        .is_err()
    );
    Ok(())
}
#[tokio::test]
async fn cache_hit_skips_fetch_and_expired_entries_fetch_again() -> TestResult {
    let (proxy, fetcher) = proxy(false)?;
    let url = "https://avatars.example.com/a.png";
    let first = proxy.load(url).await?;
    assert_eq!(proxy.load(url).await?.as_ref(), first.as_ref());
    assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);
    proxy.cache.lock().await.front_mut().ok_or("cache")?.expires =
        Instant::now() - Duration::from_secs(1);
    proxy.load(url).await?;
    assert_eq!(fetcher.calls.load(Ordering::SeqCst), 2);
    Ok(())
}
#[tokio::test]
async fn cache_evicts_oldest_and_never_retains_failed_fetches() -> TestResult {
    let (proxy, fetcher) = proxy(false)?;
    for index in 0..=CACHE_ENTRIES {
        proxy
            .load(&format!("https://avatars.example.com/{index}.png"))
            .await?;
    }
    assert_eq!(proxy.cache.lock().await.len(), CACHE_ENTRIES);
    proxy.load("https://avatars.example.com/0.png").await?;
    assert_eq!(fetcher.calls.load(Ordering::SeqCst), CACHE_ENTRIES + 2);
    let (failure, fetcher) = self::proxy(true)?;
    assert!(
        failure
            .load("https://avatars.example.com/a.png")
            .await
            .is_err()
    );
    assert!(
        failure
            .load("https://avatars.example.com/a.png")
            .await
            .is_err()
    );
    assert_eq!(fetcher.calls.load(Ordering::SeqCst), 2);
    assert!(failure.cache.lock().await.is_empty());
    Ok(())
}
#[tokio::test]
async fn invalid_source_is_rejected_before_fetch_and_debug_hides_cached_urls() -> TestResult {
    let (proxy, fetcher) = proxy(false)?;
    assert!(proxy.load("http://127.0.0.1/private").await.is_err());
    assert_eq!(fetcher.calls.load(Ordering::SeqCst), 0);
    proxy
        .load("https://avatars.example.com/a.png?private-reference=redacted")
        .await?;
    assert!(!format!("{proxy:?}").contains("private-reference"));
    Ok(())
}
struct SlowFetcher;
impl AvatarFetcher for SlowFetcher {
    fn fetch<'a>(&'a self, _: &'a reqwest::Url) -> FetchFuture<'a> {
        Box::pin(async {
            tokio::time::sleep(Duration::from_secs(20)).await;
            Err(AvatarError::UpstreamStatus)
        })
    }
}
#[tokio::test(start_paused = true)]
async fn total_deadline_returns_timeout_and_does_not_cache_failure() -> TestResult {
    let proxy = AvatarProxy {
        fetcher: Arc::new(SlowFetcher),
        ..AvatarProxy::default()
    };
    assert!(matches!(
        proxy.load("https://avatars.example.com/a.png").await,
        Err(AvatarError::Timeout)
    ));
    assert!(proxy.cache.lock().await.is_empty());
    assert_eq!(proxy.permits.available_permits(), 2);
    Ok(())
}
#[tokio::test]
async fn concurrency_overflow_returns_busy_without_waiting() -> TestResult {
    struct PendingFetcher {
        started: AtomicUsize,
        signal: tokio::sync::Notify,
    }
    impl AvatarFetcher for PendingFetcher {
        fn fetch<'a>(&'a self, _: &'a reqwest::Url) -> FetchFuture<'a> {
            Box::pin(async move {
                self.started.fetch_add(1, Ordering::SeqCst);
                self.signal.notify_one();
                std::future::pending::<Result<EncodedAvatar, AvatarError>>().await
            })
        }
    }
    let fetcher = Arc::new(PendingFetcher {
        started: AtomicUsize::new(0),
        signal: tokio::sync::Notify::new(),
    });
    let proxy = AvatarProxy {
        fetcher: fetcher.clone(),
        ..AvatarProxy::default()
    };
    let mut tasks = Vec::new();
    for index in 0..2 {
        let proxy = proxy.clone();
        tasks.push(tokio::spawn(async move {
            proxy
                .load(&format!("https://avatars.example.com/{index}.png"))
                .await
        }));
    }
    tokio::time::timeout(Duration::from_secs(1), async {
        while fetcher.started.load(Ordering::SeqCst) < 2 {
            fetcher.signal.notified().await;
        }
    })
    .await?;
    assert!(matches!(
        proxy.load("https://avatars.example.com/a.png").await,
        Err(AvatarError::Busy)
    ));
    assert_eq!(fetcher.started.load(Ordering::SeqCst), 2);
    for task in tasks {
        task.abort();
        assert!(task.await.is_err_and(|error| error.is_cancelled()));
    }
    Ok(())
}
