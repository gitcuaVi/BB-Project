mod network;
mod policy;
mod raster;
#[cfg(test)]
mod tests;
use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, Semaphore};
const MAX_INPUT_BYTES: usize = 512 * 1024;
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(2);
const CACHE_TTL: Duration = Duration::from_secs(300);
const CACHE_ENTRIES: usize = 64;
const CACHE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug)]
pub enum AvatarError {
    InvalidUrl,
    BlockedAddress,
    Busy,
    Timeout,
    UpstreamStatus,
    ContentType,
    TooLarge,
    Worker(tokio::task::JoinError),
    Dns(std::io::Error),
    Network(reqwest::Error),
    Decode(image::ImageError),
}
impl std::fmt::Display for AvatarError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidUrl => "invalid avatar URL",
            Self::BlockedAddress => "avatar address blocked",
            Self::Busy => "avatar proxy busy",
            Self::Timeout => "avatar timeout",
            Self::UpstreamStatus => "avatar upstream status",
            Self::ContentType => "unsupported avatar type",
            Self::TooLarge => "avatar size limit",
            Self::Worker(_) => "avatar worker failed",
            Self::Dns(_) => "avatar DNS failed",
            Self::Network(_) => "avatar network failed",
            Self::Decode(_) => "invalid avatar image",
        })
    }
}
impl std::error::Error for AvatarError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Dns(e) => Some(e),
            Self::Network(e) => Some(e),
            Self::Decode(e) => Some(e),
            Self::Worker(e) => Some(e),
            _ => None,
        }
    }
}
struct CacheEntry {
    key: String,
    bytes: Arc<[u8]>,
    expires: Instant,
}
#[derive(Clone)]
pub struct AvatarProxy {
    cache: Arc<Mutex<VecDeque<CacheEntry>>>,
    permits: Arc<Semaphore>,
    fetcher: Arc<dyn network::AvatarFetcher>,
}
impl std::fmt::Debug for AvatarProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AvatarProxy").finish_non_exhaustive()
    }
}
impl Default for AvatarProxy {
    fn default() -> Self {
        Self {
            cache: Arc::new(Mutex::new(VecDeque::new())),
            permits: Arc::new(Semaphore::new(2)),
            fetcher: Arc::new(network::HttpsFetcher::default()),
        }
    }
}
impl AvatarProxy {
    pub async fn load(&self, source: &str) -> Result<Arc<[u8]>, AvatarError> {
        let url = policy::source_url(source)?;
        let key = url.as_str().to_owned();
        {
            let mut cache = self.cache.lock().await;
            cache.retain(|entry| entry.expires > Instant::now());
            if let Some(entry) = cache.iter().find(|entry| entry.key == key) {
                return Ok(entry.bytes.clone());
            }
        }
        let permit = self
            .permits
            .clone()
            .try_acquire_owned()
            .map_err(|_| AvatarError::Busy)?;
        let operation = async {
            let encoded = self.fetcher.fetch(&url).await?;
            // The permit lives in the blocking decoder, even when a timeout cancels its waiter.
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                raster::normalize(encoded)
            })
            .await
            .map_err(AvatarError::Worker)?
        };
        let bytes: Arc<[u8]> = tokio::time::timeout(FETCH_TIMEOUT, operation)
            .await
            .map_err(|_| AvatarError::Timeout)??
            .into();
        let mut cache = self.cache.lock().await;
        cache.retain(|entry| entry.expires > Instant::now() && entry.key != key);
        while cache.len() >= CACHE_ENTRIES
            || cache.iter().map(|entry| entry.bytes.len()).sum::<usize>() + bytes.len()
                > CACHE_BYTES
        {
            cache.pop_front();
        }
        cache.push_back(CacheEntry {
            key,
            bytes: bytes.clone(),
            expires: Instant::now() + CACHE_TTL,
        });
        Ok(bytes)
    }
}
