//! Typed pages of the Cloud package change feed.

use super::{DownloadError, MAX_MANIFEST_BYTES, PackageDownloadClient, transport};
use crate::device_activation::DeviceCredentials;
use crate::package_verification::{
    PublishedPackage, StudioVersion, is_opaque_id, is_sha256_hex, present_value,
};
use live_quiz_connector_core::UtcTimestamp;
use reqwest::{Response, StatusCode, header};
use serde::Deserialize;
use std::fmt;

const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_CHANGES: usize = 200;

#[derive(Debug)]
pub enum CatalogError {
    InvalidCursor,
    CursorExpired,
    InvalidPage,
    Transport(DownloadError),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCursor => f.write_str("invalid catalog cursor"),
            Self::CursorExpired => f.write_str("Cloud catalog cursor expired"),
            Self::InvalidPage => f.write_str("invalid Cloud catalog page"),
            Self::Transport(error) => write!(f, "read Cloud catalog: {error}"),
        }
    }
}

impl std::error::Error for CatalogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogCursor(String);

impl CatalogCursor {
    pub fn parse(value: &str) -> Result<Self, CatalogError> {
        if (1..=512).contains(&value.chars().count()) {
            Ok(Self(value.to_owned()))
        } else {
            Err(CatalogError::InvalidCursor)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPage {
    pub next_cursor: CatalogCursor,
    pub has_more: bool,
    pub server_time: UtcTimestamp,
    pub changes: Vec<CatalogChange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogChange {
    pub change_id: String,
    pub changed_at: UtcTimestamp,
    pub package: PackageChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageVersionIdentity {
    pub package_id: String,
    pub game_pack_id: String,
    pub game_pack_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageChange {
    Published(PublishedPackage),
    Deprecated(PackageVersionIdentity),
    Revoked(PackageVersionIdentity),
}

impl PackageDownloadClient {
    /// Reads one page. The caller commits its changes before persisting `next_cursor`.
    pub async fn read_catalog_page(
        &self,
        credentials: &DeviceCredentials,
        version: StudioVersion,
        cursor: Option<&CatalogCursor>,
    ) -> Result<CatalogPage, CatalogError> {
        let mut url = self.origin.clone();
        url.set_path("/v1/sync/changes");
        if let Some(cursor) = cursor {
            url.query_pairs_mut().append_pair("cursor", cursor.as_str());
        }
        let response = self
            .http
            .get(url)
            .header("Studio-Version", version.to_string())
            .header(header::ACCEPT, "application/json")
            .bearer_auth(credentials.expose_access_token())
            .send()
            .await
            .map_err(|error| CatalogError::Transport(transport(error)))?;
        match response.status() {
            StatusCode::OK => decode_page(&read_json(response).await?),
            StatusCode::GONE => {
                let body = read_json(response).await?;
                let envelope: CursorErrorEnvelope =
                    serde_json::from_slice(&body).map_err(|_| CatalogError::InvalidPage)?;
                if envelope.schema_version == 1
                    && is_opaque_id(&envelope.request_id)
                    && envelope.error.code == "sync_cursor_expired"
                    && envelope.error.category == "conflict"
                    && !envelope.error.is_retryable
                {
                    Err(CatalogError::CursorExpired)
                } else {
                    Err(CatalogError::InvalidPage)
                }
            }
            status => Err(CatalogError::Transport(DownloadError::HttpStatus(
                status.as_u16(),
            ))),
        }
    }
}

async fn read_json(mut response: Response) -> Result<Vec<u8>, CatalogError> {
    let is_json = super::header_text(&response, header::CONTENT_TYPE)
        .and_then(|value| value.split(';').next())
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("application/json"));
    if !is_json
        || response
            .content_length()
            .is_some_and(|size| size > MAX_PAGE_BYTES as u64)
    {
        return Err(CatalogError::InvalidPage);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| CatalogError::Transport(transport(error)))?
    {
        if chunk.len() > MAX_PAGE_BYTES - bytes.len() {
            return Err(CatalogError::InvalidPage);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[derive(Deserialize)]
struct CursorErrorEnvelope {
    schema_version: u8,
    request_id: String,
    error: CursorErrorDetail,
}

#[derive(Deserialize)]
struct CursorErrorDetail {
    code: String,
    category: String,
    is_retryable: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePage {
    schema_version: u8,
    next_cursor: String,
    has_more: bool,
    server_time: UtcTimestamp,
    changes: Vec<WireChange>,
}

#[derive(Deserialize)]
enum ChangeType {
    #[serde(rename = "package_published")]
    Published,
    #[serde(rename = "package_deprecated")]
    Deprecated,
    #[serde(rename = "package_revoked")]
    Revoked,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireChange {
    change_id: String,
    change_type: ChangeType,
    game_pack_id: String,
    package_id: String,
    game_pack_version: String,
    changed_at: UtcTimestamp,
    #[serde(default, deserialize_with = "present_value")]
    manifest_sha256: Option<String>,
    #[serde(default, deserialize_with = "present_value")]
    manifest_size_bytes: Option<u64>,
    #[serde(default, deserialize_with = "present_value")]
    minimum_studio_version: Option<String>,
}

fn decode_page(bytes: &[u8]) -> Result<CatalogPage, CatalogError> {
    let page: WirePage = serde_json::from_slice(bytes).map_err(|_| CatalogError::InvalidPage)?;
    if page.schema_version != 1 || page.changes.len() > MAX_CHANGES {
        return Err(CatalogError::InvalidPage);
    }
    Ok(CatalogPage {
        next_cursor: CatalogCursor::parse(&page.next_cursor)
            .map_err(|_| CatalogError::InvalidPage)?,
        has_more: page.has_more,
        server_time: page.server_time,
        changes: page
            .changes
            .into_iter()
            .map(decode_change)
            .collect::<Result<_, _>>()?,
    })
}

fn decode_change(change: WireChange) -> Result<CatalogChange, CatalogError> {
    if ![&change.change_id, &change.game_pack_id, &change.package_id]
        .iter()
        .all(|id| is_opaque_id(id))
        || StudioVersion::parse(&change.game_pack_version).is_none()
    {
        return Err(CatalogError::InvalidPage);
    }
    let package = match (
        change.change_type,
        change.manifest_sha256,
        change.manifest_size_bytes,
        change.minimum_studio_version,
    ) {
        (ChangeType::Published, Some(sha256), Some(size), Some(minimum))
            if is_sha256_hex(&sha256)
                && (1..=MAX_MANIFEST_BYTES).contains(&size)
                && StudioVersion::parse(&minimum).is_some() =>
        {
            PackageChange::Published(PublishedPackage {
                package_id: change.package_id,
                game_pack_id: change.game_pack_id,
                game_pack_version: change.game_pack_version,
                manifest_sha256: sha256,
                manifest_size_bytes: size,
                minimum_studio_version: minimum,
            })
        }
        (kind @ (ChangeType::Deprecated | ChangeType::Revoked), None, None, None) => {
            let identity = PackageVersionIdentity {
                package_id: change.package_id,
                game_pack_id: change.game_pack_id,
                game_pack_version: change.game_pack_version,
            };
            if matches!(kind, ChangeType::Deprecated) {
                PackageChange::Deprecated(identity)
            } else {
                PackageChange::Revoked(identity)
            }
        }
        _ => return Err(CatalogError::InvalidPage),
    };
    Ok(CatalogChange {
        change_id: change.change_id,
        changed_at: change.changed_at,
        package,
    })
}

#[cfg(test)]
mod tests;
