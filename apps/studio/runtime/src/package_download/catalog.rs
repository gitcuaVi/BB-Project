//! Typed pages of the Cloud package change feed.

pub mod browser;

use super::{DownloadError, MAX_MANIFEST_BYTES, PackageDownloadClient, transport};
use crate::device_activation::{DeviceAccessError, DeviceCredentials, read_device_access_error};
use crate::package_verification::{
    PublishedPackage, StudioVersion, is_opaque_id, is_sha256_hex, present_value,
};
use live_quiz_connector_core::UtcTimestamp;
use live_quiz_persistence_sqlite::{
    LocalDatabase, PersistenceError,
    catalog::{CatalogAction, CatalogChange as StoredChange, CatalogCommit, CatalogSource},
};
use reqwest::{Response, StatusCode, header};
use serde::Deserialize;
use std::{fmt, path::Path};

const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_CHANGES: usize = 200;

#[derive(Debug)]
pub enum CatalogError {
    InvalidCursor,
    CursorExpired,
    InvalidPage,
    DeviceAccess(DeviceAccessError),
    Transport(DownloadError),
    Persistence(PersistenceError),
    Worker(tokio::task::JoinError),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCursor => f.write_str("invalid catalog cursor"),
            Self::CursorExpired => f.write_str("Cloud catalog cursor expired"),
            Self::InvalidPage => f.write_str("invalid Cloud catalog page"),
            Self::DeviceAccess(error) => error.fmt(f),
            Self::Transport(error) => write!(f, "read Cloud catalog: {error}"),
            Self::Persistence(error) => write!(f, "persist Cloud catalog: {error}"),
            Self::Worker(error) => write!(f, "catalog persistence task failed: {error}"),
        }
    }
}

impl std::error::Error for CatalogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(error) => Some(error),
            Self::DeviceAccess(error) => Some(error),
            Self::Persistence(error) => Some(error),
            Self::Worker(error) => Some(error),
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
    /// Sync one page. HTTP runs outside the database transaction. A failed full-feed retry
    /// leaves the previous checkpoint and local content available.
    pub async fn sync_catalog_page(
        &self,
        database_path: &Path,
        credentials: &DeviceCredentials,
        version: StudioVersion,
    ) -> Result<CatalogPage, CatalogError> {
        let read_path = database_path.to_owned();
        let origin = self.origin.origin().ascii_serialization();
        let device_id = credentials.device_id().to_owned();
        let read_origin = origin.clone();
        let read_device = device_id.clone();
        let checkpoint = tokio::task::spawn_blocking(move || {
            LocalDatabase::open(read_path)?.catalog_cursor(CatalogSource {
                origin: &read_origin,
                device_id: &read_device,
            })
        })
        .await
        .map_err(CatalogError::Worker)?
        .map_err(CatalogError::Persistence)?;
        let cursor = checkpoint
            .as_deref()
            .map(CatalogCursor::parse)
            .transpose()?;
        let (page, request_cursor) = match self
            .read_catalog_page(credentials, version, cursor.as_ref())
            .await
        {
            Err(CatalogError::CursorExpired) if cursor.is_some() => (
                self.read_catalog_page(credentials, version, None).await?,
                None,
            ),
            result => (result?, cursor.as_ref()),
        };
        // Refuse an advancing page with the same opaque token, which would replay indefinitely.
        if (page.has_more || !page.changes.is_empty()) && request_cursor == Some(&page.next_cursor)
        {
            return Err(CatalogError::InvalidPage);
        }
        let write_path = database_path.to_owned();
        tokio::task::spawn_blocking(move || {
            let changes: Vec<_> = page
                .changes
                .iter()
                .map(|change| storage_change(&change.package))
                .collect();
            LocalDatabase::open(write_path)?.commit_catalog_page(CatalogCommit {
                source: CatalogSource {
                    origin: &origin,
                    device_id: &device_id,
                },
                expected_cursor: checkpoint.as_deref(),
                next_cursor: page.next_cursor.as_str(),
                changes: &changes,
            })?;
            Ok(page)
        })
        .await
        .map_err(CatalogError::Worker)?
        .map_err(CatalogError::Persistence)
    }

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
            StatusCode::UNAUTHORIZED => Err(match read_device_access_error(response).await {
                Ok(error) => CatalogError::DeviceAccess(error),
                Err(_) => CatalogError::Transport(DownloadError::HttpStatus(401)),
            }),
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

fn storage_change(package: &PackageChange) -> StoredChange<'_> {
    match package {
        PackageChange::Published(published) => StoredChange {
            package_id: &published.package_id,
            game_pack_id: &published.game_pack_id,
            game_pack_version: &published.game_pack_version,
            action: CatalogAction::Published {
                sha256: &published.manifest_sha256,
                size_bytes: published.manifest_size_bytes,
                minimum_studio_version: &published.minimum_studio_version,
            },
        },
        PackageChange::Deprecated(identity) | PackageChange::Revoked(identity) => StoredChange {
            package_id: &identity.package_id,
            game_pack_id: &identity.game_pack_id,
            game_pack_version: &identity.game_pack_version,
            action: if matches!(package, PackageChange::Revoked(_)) {
                CatalogAction::Revoked
            } else {
                CatalogAction::Deprecated
            },
        },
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
