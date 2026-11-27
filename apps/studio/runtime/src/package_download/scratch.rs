use super::{DownloadError, transport};
use crate::package_verification::PackageFile;
use reqwest::Response;
use sha2::{Digest, Sha256};
use std::io::{self, SeekFrom};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
};

fn failed(operation: &'static str) -> impl FnOnce(io::Error) -> DownloadError {
    move |source| DownloadError::Scratch { operation, source }
}

/// A complete file is reusable after restart only after checking its checksum again.
pub(super) async fn resume_offset(
    file: &mut File,
    asset: &PackageFile,
) -> Result<Option<u64>, DownloadError> {
    let size = file
        .seek(SeekFrom::End(0))
        .await
        .map_err(failed("inspect package scratch file"))?;
    if size < asset.size_bytes {
        return Ok(Some(size));
    }
    if size == asset.size_bytes && checksum_matches(file, asset).await? {
        return Ok(None);
    }
    file.set_len(0)
        .await
        .map_err(failed("reset invalid package scratch file"))?;
    Ok(Some(0))
}

pub(super) async fn receive(
    file: &mut File,
    response: Response,
    asset: &PackageFile,
    write_from: u64,
) -> Result<(), DownloadError> {
    if write_from == 0 {
        file.set_len(0)
            .await
            .map_err(failed("replace package scratch bytes"))?;
    }
    file.seek(SeekFrom::Start(write_from))
        .await
        .map_err(failed("seek package scratch file"))?;

    let result = copy_body(file, response, asset.size_bytes - write_from).await;
    file.flush()
        .await
        .map_err(failed("flush package scratch bytes"))?;
    if matches!(result, Err(DownloadError::WrongSize)) {
        file.set_len(write_from)
            .await
            .map_err(failed("discard oversized package response"))?;
    }
    if result? != asset.size_bytes - write_from {
        // A short response leaves a contiguous prefix for a future request.
        return Err(DownloadError::WrongSize);
    }
    if !checksum_matches(file, asset).await? {
        file.set_len(0)
            .await
            .map_err(failed("discard package with wrong checksum"))?;
        return Err(DownloadError::WrongChecksum);
    }
    file.sync_data()
        .await
        .map_err(failed("sync verified scratch file"))
}

async fn copy_body(
    file: &mut File,
    mut response: Response,
    remaining: u64,
) -> Result<u64, DownloadError> {
    let mut written = 0;
    while let Some(chunk) = response.chunk().await.map_err(transport)? {
        let length = chunk.len() as u64;
        if length > remaining - written {
            return Err(DownloadError::WrongSize);
        }
        file.write_all(&chunk)
            .await
            .map_err(failed("write package scratch bytes"))?;
        written += length;
    }
    Ok(written)
}

async fn checksum_matches(file: &mut File, asset: &PackageFile) -> Result<bool, DownloadError> {
    file.seek(SeekFrom::Start(0))
        .await
        .map_err(failed("rewind package scratch file"))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut remaining = asset.size_bytes;
    while remaining > 0 {
        let size = buffer.len().min(remaining as usize);
        let size = file
            .read(&mut buffer[..size])
            .await
            .map_err(failed("read package scratch bytes"))?;
        if size == 0 {
            return Ok(false);
        }
        remaining -= size as u64;
        hasher.update(&buffer[..size]);
    }
    Ok(format!("{:x}", hasher.finalize()) == asset.sha256)
}
