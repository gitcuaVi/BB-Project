//! Cloud artifact transport. Only a signed manifest can authorize file downloads.

pub mod catalog;
pub mod install;
mod scratch;

use crate::device_activation::{
    DeviceAccessError, DeviceCredentials, https_origin, read_device_access_error,
};
use crate::package_verification::{
    PackageManifest, RejectReason, VerificationContext, is_sha256_hex, verify_manifest,
};
use reqwest::{Client, Response, StatusCode, Url, header};
use std::{fmt, io, time::Duration};
use tokio::fs::File;

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

#[derive(Debug)]
pub enum DownloadError {
    InvalidOrigin,
    InvalidMetadata,
    UnknownFile,
    Transport,
    Timeout,
    HttpStatus(u16),
    DeviceAccess(DeviceAccessError),
    InvalidRedirect,
    InvalidHeaders,
    WrongSize,
    WrongChecksum,
    Verification(RejectReason),
    Scratch {
        operation: &'static str,
        source: io::Error,
    },
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOrigin => f.write_str("package download requires an HTTPS origin"),
            Self::InvalidMetadata => f.write_str("invalid package download metadata"),
            Self::UnknownFile => f.write_str("file is absent from the signed manifest"),
            Self::Transport => f.write_str("package download connection failed"),
            Self::Timeout => f.write_str("package download timed out"),
            Self::HttpStatus(status) => write!(f, "package download returned HTTP {status}"),
            Self::DeviceAccess(error) => error.fmt(f),
            Self::InvalidRedirect => f.write_str("unexpected package download redirect"),
            Self::InvalidHeaders => f.write_str("invalid package download headers"),
            Self::WrongSize => {
                f.write_str("downloaded package bytes do not match the expected size")
            }
            Self::WrongChecksum => {
                f.write_str("downloaded file does not match the signed checksum")
            }
            Self::Verification(reason) => write!(f, "reject package manifest: {reason}"),
            Self::Scratch { operation, source } => write!(f, "{operation}: {source}"),
        }
    }
}

impl std::error::Error for DownloadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Verification(reason) => Some(reason),
            Self::DeviceAccess(error) => Some(error),
            Self::Scratch { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// A signed manifest downloaded from this Cloud origin. Retains the exact bytes for caching.
#[derive(Debug)]
pub struct DownloadedManifest {
    origin: reqwest::Url,
    bytes: Vec<u8>,
    manifest: PackageManifest,
}

impl DownloadedManifest {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn manifest(&self) -> &PackageManifest {
        &self.manifest
    }
}

#[derive(Clone)]
pub struct PackageDownloadClient {
    origin: Url,
    http: Client,
}

impl fmt::Debug for PackageDownloadClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PackageDownloadClient")
            .finish_non_exhaustive()
    }
}

impl PackageDownloadClient {
    pub fn new(cloud_origin: &str) -> Result<Self, DownloadError> {
        Self::for_origin(https_origin(cloud_origin).ok_or(DownloadError::InvalidOrigin)?)
    }

    fn for_origin(origin: Url) -> Result<Self, DownloadError> {
        let http = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .read_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(300))
            .build()
            .map_err(transport)?;
        Ok(Self { origin, http })
    }

    pub async fn download_manifest(
        &self,
        credentials: &DeviceCredentials,
        context: VerificationContext<'_>,
    ) -> Result<DownloadedManifest, DownloadError> {
        let published = context.published;
        let size = published.manifest_size_bytes;
        if !(1..=MAX_MANIFEST_BYTES).contains(&size) || !is_sha256_hex(&published.manifest_sha256) {
            return Err(DownloadError::InvalidMetadata);
        }
        let url = self.artifact_url(&published.package_id, &["manifest"])?;
        let mut response = self.fetch(url, credentials, None).await?;
        require_status(&response, StatusCode::OK)?;
        require_representation(&response, &etag(&published.manifest_sha256), size)?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(transport)? {
            if (bytes.len() as u64 + chunk.len() as u64) > size {
                return Err(DownloadError::WrongSize);
            }
            bytes.extend_from_slice(&chunk);
        }
        let manifest = verify_manifest(&bytes, context).map_err(DownloadError::Verification)?;
        Ok(DownloadedManifest {
            origin: self.origin.clone(),
            bytes,
            manifest,
        })
    }

    /// `scratch` is exclusively owned by the caller and opened read/write without append mode.
    /// Keep it for this exact package/file if a retry or restart is needed.
    pub async fn download_file(
        &self,
        credentials: &DeviceCredentials,
        downloaded: &DownloadedManifest,
        path: &str,
        scratch: &mut File,
    ) -> Result<(), DownloadError> {
        if downloaded.origin != self.origin {
            return Err(DownloadError::InvalidMetadata);
        }
        let asset = downloaded
            .manifest
            .files
            .iter()
            .find(|file| file.path == path)
            .ok_or(DownloadError::UnknownFile)?;
        let offset = match scratch::resume_offset(scratch, asset).await? {
            None => return Ok(()),
            Some(offset) => offset,
        };
        let url = self.artifact_url(&downloaded.manifest.package_id, &["files", &asset.sha256])?;
        let tag = etag(&asset.sha256);
        let range = (offset > 0).then(|| (format!("bytes={offset}-"), tag.as_str()));
        let mut response = self.fetch(url.clone(), credentials, range.as_ref()).await?;
        if response.status() == StatusCode::FOUND {
            let location = response
                .headers()
                .get(header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or(DownloadError::InvalidRedirect)?;
            let target = url
                .join(location)
                .map_err(|_| DownloadError::InvalidRedirect)?;
            if target.scheme() != self.origin.scheme()
                || target.host().is_none()
                || !target.username().is_empty()
                || target.password().is_some()
                || target.fragment().is_some()
            {
                return Err(DownloadError::InvalidRedirect);
            }
            response = self.fetch(target, credentials, range.as_ref()).await?;
        }
        let write_from = match response.status() {
            StatusCode::OK => 0,
            StatusCode::PARTIAL_CONTENT if offset > 0 => {
                let expected = format!(
                    "bytes {offset}-{}/{}",
                    asset.size_bytes - 1,
                    asset.size_bytes
                );
                if header_text(&response, header::CONTENT_RANGE) != Some(expected.as_str()) {
                    return Err(DownloadError::InvalidHeaders);
                }
                offset
            }
            status => return Err(DownloadError::HttpStatus(status.as_u16())),
        };
        require_representation(&response, &tag, asset.size_bytes - write_from)?;
        scratch::receive(scratch, response, asset, write_from).await
    }

    fn artifact_url(&self, package_id: &str, suffix: &[&str]) -> Result<Url, DownloadError> {
        if !(1..=256).contains(&package_id.chars().count())
            || matches!(package_id, "." | "..")
            || package_id.chars().any(char::is_control)
        {
            return Err(DownloadError::InvalidMetadata);
        }
        let mut url = self.origin.clone();
        url.path_segments_mut()
            .map_err(|_| DownloadError::InvalidOrigin)?
            .extend(["v1", "packages", package_id])
            .extend(suffix.iter().copied());
        Ok(url)
    }

    async fn fetch(
        &self,
        url: Url,
        credentials: &DeviceCredentials,
        range: Option<&(String, &str)>,
    ) -> Result<Response, DownloadError> {
        let is_cloud = url.origin() == self.origin.origin();
        let mut request = self
            .http
            .get(url)
            .header(header::ACCEPT_ENCODING, "identity");
        if is_cloud {
            request = request.bearer_auth(credentials.expose_access_token());
        }
        if let Some((bytes, tag)) = range {
            request = request
                .header(header::RANGE, bytes)
                .header(header::IF_RANGE, *tag);
        }
        let response = request.send().await.map_err(transport)?;
        if is_cloud && response.status() == StatusCode::UNAUTHORIZED {
            return Err(match read_device_access_error(response).await {
                Ok(error) => DownloadError::DeviceAccess(error),
                Err(_) => DownloadError::HttpStatus(401),
            });
        }
        Ok(response)
    }
}

fn etag(sha256: &str) -> String {
    format!("\"{sha256}\"")
}

fn transport(error: reqwest::Error) -> DownloadError {
    if error.is_timeout() {
        DownloadError::Timeout
    } else {
        DownloadError::Transport
    }
}

fn header_text(response: &Response, name: header::HeaderName) -> Option<&str> {
    response.headers().get(name)?.to_str().ok()
}

fn require_status(response: &Response, expected: StatusCode) -> Result<(), DownloadError> {
    if response.status() == expected {
        Ok(())
    } else {
        Err(DownloadError::HttpStatus(response.status().as_u16()))
    }
}

fn require_representation(
    response: &Response,
    expected_tag: &str,
    remaining: u64,
) -> Result<(), DownloadError> {
    let encoding = response.headers().get(header::CONTENT_ENCODING);
    if header_text(response, header::ETAG) != Some(expected_tag)
        || encoding.is_some_and(|value| value != "identity")
    {
        return Err(DownloadError::InvalidHeaders);
    }
    if response
        .content_length()
        .is_some_and(|length| length != remaining)
    {
        return Err(DownloadError::WrongSize);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
