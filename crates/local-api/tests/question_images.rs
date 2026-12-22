use live_quiz_local_api::question_images::*;
use live_quiz_local_api::*;
use std::{error::Error, net::SocketAddr, path::Path, sync::Arc};
use tokio::sync::oneshot;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Debug)]
struct FakeImages;
impl QuestionImageSource for FakeImages {
    fn load(&self, asset_id: &str) -> Result<Option<QuestionImage>, Box<dyn Error + Send + Sync>> {
        let image_type = match asset_id {
            "mèo/1.png" => QuestionImageType::Png,
            "photo" => QuestionImageType::Jpeg,
            "broken" => return Err("C:\\private\\local.sqlite is locked".into()),
            _ => return Ok(None),
        };
        Ok(Some(QuestionImage {
            image_type,
            bytes: vec![1, 2, 3],
        }))
    }
}

struct Server {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    serving: tokio::task::JoinHandle<Result<(), BootstrapError>>,
}
impl Server {
    async fn start(
        root: &Path,
        question_images: Option<Arc<dyn QuestionImageSource>>,
    ) -> TestResult<Self> {
        let overlay = root.join("overlay");
        std::fs::create_dir_all(&overlay)?;
        std::fs::write(
            overlay.join("index.html"),
            format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{OVERLAY_CSP}\">"),
        )?;
        let server = BoundServer::bind(BootstrapConfig {
            lock_path: root.join("server.lock"),
            preferred_port: None,
            overlay: OverlayAssets::load(&overlay)?,
            services: RuntimeServices {
                question_images,
                ..Default::default()
            },
        })
        .await?;
        let address = server.address();
        let (stop, stopped) = oneshot::channel();
        let serving = tokio::spawn(server.serve(async {
            let _ = stopped.await;
        }));
        Ok(Self {
            address,
            stop,
            serving,
        })
    }
    async fn get(&self, path: &str, site: Option<&str>) -> TestResult<reqwest::Response> {
        let request = reqwest::Client::builder()
            .no_proxy()
            .build()?
            .get(format!("http://{}{path}", self.address));
        Ok(match site {
            Some(site) => request.header("sec-fetch-site", site),
            None => request,
        }
        .send()
        .await?)
    }
    async fn shutdown(self) -> TestResult {
        self.stop.send(()).map_err(|_| "shutdown")?;
        self.serving.await??;
        Ok(())
    }
}

#[tokio::test]
async fn serves_images_to_the_overlay_without_a_bearer() -> TestResult {
    let directory = tempfile::tempdir()?;
    let server = Server::start(directory.path(), Some(Arc::new(FakeImages))).await?;
    // Giống `encodeURIComponent` phía Overlay: dấu / trong ID không tách path.
    let image = server
        .get("/assets/m%C3%A8o%2F1.png", Some("same-origin"))
        .await?;
    assert_eq!(image.status(), 200);
    assert_eq!(image.headers()["content-type"], "image/png");
    assert_eq!(image.headers()["x-content-type-options"], "nosniff");
    assert_eq!(image.headers()["cache-control"], "no-store");
    assert_eq!(image.bytes().await?.as_ref(), [1, 2, 3]);
    let photo = server.get("/assets/photo", None).await?;
    assert_eq!(photo.headers()["content-type"], "image/jpeg");
    server.shutdown().await
}

#[tokio::test]
async fn rejects_unknown_images_other_sites_and_hides_source_errors() -> TestResult {
    let directory = tempfile::tempdir()?;
    let server = Server::start(directory.path(), Some(Arc::new(FakeImages))).await?;
    let oversized = format!("/assets/{}", "a".repeat(257));
    for (path, site, status) in [
        ("/assets/unknown", None, 404),
        ("/assets/%2e%2e%2flocal.sqlite", None, 404),
        ("/assets/%ff", None, 400),
        (oversized.as_str(), None, 400),
        ("/assets/photo", Some("cross-site"), 403),
        ("/assets/broken", None, 500),
    ] {
        let response = server.get(path, site).await?;
        assert_eq!(response.status(), status, "{path}");
        assert!(response.bytes().await?.is_empty(), "{path}");
    }
    server.shutdown().await
}

#[tokio::test]
async fn is_unavailable_without_an_image_source() -> TestResult {
    let directory = tempfile::tempdir()?;
    let server = Server::start(directory.path(), None).await?;
    assert_eq!(server.get("/assets/photo", None).await?.status(), 503);
    server.shutdown().await
}
