use super::*;
use std::{future::Future, pin::Pin};
pub(super) struct EncodedAvatar {
    pub mime: String,
    pub bytes: Vec<u8>,
}
pub(super) type FetchFuture<'a> =
    Pin<Box<dyn Future<Output = Result<EncodedAvatar, AvatarError>> + Send + 'a>>;
pub(super) trait AvatarFetcher: Send + Sync {
    fn fetch<'a>(&'a self, url: &'a reqwest::Url) -> FetchFuture<'a>;
}
pub(super) struct HttpsFetcher {
    dns: Arc<Semaphore>,
}
impl Default for HttpsFetcher {
    fn default() -> Self {
        Self {
            dns: Arc::new(Semaphore::new(2)),
        }
    }
}
impl AvatarFetcher for HttpsFetcher {
    fn fetch<'a>(&'a self, url: &'a reqwest::Url) -> FetchFuture<'a> {
        Box::pin(async move {
            let host = url.host_str().ok_or(AvatarError::InvalidUrl)?;
            let dns_permit = self
                .dns
                .clone()
                .try_acquire_owned()
                .map_err(|_| AvatarError::Busy)?;
            let owned_host = host.to_owned();
            // Native DNS cannot be forcibly cancelled. Keep a separate permit inside its
            // blocking task so caller timeouts never create an unbounded resolver backlog.
            let addresses = tokio::task::spawn_blocking(move || {
                use std::net::ToSocketAddrs;
                let _permit = dns_permit;
                (owned_host.as_str(), 443)
                    .to_socket_addrs()
                    .map(|addresses| addresses.take(33).collect::<Vec<_>>())
                    .map_err(AvatarError::Dns)
            })
            .await
            .map_err(AvatarError::Worker)??;
            let addresses = policy::checked_addresses(addresses)?;
            let client = reqwest::Client::builder()
                .https_only(true)
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .referer(false)
                .connect_timeout(Duration::from_secs(1))
                .timeout(FETCH_TIMEOUT)
                .no_gzip()
                .no_brotli()
                .no_deflate()
                .no_zstd()
                .resolve_to_addrs(host, &addresses)
                .build()
                .map_err(network_error)?;
            download(&client, url).await
        })
    }
}
fn network_error(error: reqwest::Error) -> AvatarError {
    AvatarError::Network(error.without_url())
}
pub(super) async fn download(
    client: &reqwest::Client,
    url: &reqwest::Url,
) -> Result<EncodedAvatar, AvatarError> {
    // This client never has browser Authorization, Cookie, Referer or local request headers.
    let mut response = client
        .get(url.clone())
        .header("accept", "image/png, image/jpeg, image/webp")
        .send()
        .await
        .map_err(network_error)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(AvatarError::UpstreamStatus);
    }
    let mime = response
        .headers()
        .get("content-type")
        .and_then(|h| h.to_str().ok())
        .ok_or(AvatarError::ContentType)?;
    let mime = mime
        .split(';')
        .next()
        .ok_or(AvatarError::ContentType)?
        .trim()
        .to_ascii_lowercase();
    if !matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/webp") {
        return Err(AvatarError::ContentType);
    }
    if response
        .headers()
        .get("content-encoding")
        .is_some_and(|h| h != "identity")
    {
        return Err(AvatarError::ContentType);
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_INPUT_BYTES as u64)
    {
        return Err(AvatarError::TooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network_error)? {
        if bytes.len() + chunk.len() > MAX_INPUT_BYTES {
            return Err(AvatarError::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(EncodedAvatar { mime, bytes })
}
