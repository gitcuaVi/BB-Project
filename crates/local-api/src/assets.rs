use crate::BootstrapError;
use std::io::Read;
use std::{collections::HashMap, path::Path, sync::Arc};

pub const OVERLAY_CSP: &str = "default-src 'self'; connect-src 'self' ws://127.0.0.1:* ws://localhost:*; img-src 'self' data:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; script-src 'self'";
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_FILES: usize = 512;
#[derive(Debug, Clone)]
pub(crate) struct Asset {
    pub bytes: Arc<[u8]>,
    pub mime: &'static str,
}
#[derive(Debug, Clone)]
pub struct OverlayAssets {
    pub(crate) files: Arc<HashMap<String, Asset>>,
}
impl OverlayAssets {
    /// Read a trusted production build before serving. No filesystem paths are opened per request.
    pub fn load(root: &Path) -> Result<Self, BootstrapError> {
        let mut files = HashMap::new();
        let mut total = 0;
        load_directory(root, root, &mut files, &mut total, 0)?;
        let index = files
            .get("index.html")
            .ok_or(BootstrapError::InvalidAssets)?;
        let html = std::str::from_utf8(&index.bytes).map_err(|_| BootstrapError::InvalidAssets)?;
        if !html.contains(OVERLAY_CSP) {
            return Err(BootstrapError::InvalidAssets);
        }
        Ok(Self {
            files: Arc::new(files),
        })
    }
}
fn load_directory(
    root: &Path,
    dir: &Path,
    files: &mut HashMap<String, Asset>,
    total: &mut u64,
    depth: usize,
) -> Result<(), BootstrapError> {
    if depth > 8 {
        return Err(BootstrapError::AssetLimit);
    }
    let metadata = std::fs::symlink_metadata(dir)
        .map_err(|e| BootstrapError::io("inspect overlay directory", e))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(BootstrapError::InvalidAssets);
    }
    for entry in
        std::fs::read_dir(dir).map_err(|e| BootstrapError::io("read overlay directory", e))?
    {
        let entry = entry.map_err(|e| BootstrapError::io("read overlay entry", e))?;
        let path = entry.path();
        let metadata = std::fs::symlink_metadata(&path)
            .map_err(|e| BootstrapError::io("inspect overlay asset", e))?;
        if metadata.file_type().is_symlink() {
            return Err(BootstrapError::InvalidAssets);
        }
        if metadata.is_dir() {
            load_directory(root, &path, files, total, depth + 1)?;
            continue;
        }
        let mime = match path.extension().and_then(|v| v.to_str()) {
            Some("html") => "text/html; charset=utf-8",
            Some("js") => "text/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("png") => "image/png",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("webp") => "image/webp",
            Some("svg") => "image/svg+xml",
            Some("ico") => "image/x-icon",
            Some("woff") => "font/woff",
            Some("woff2") => "font/woff2",
            _ => continue,
        };
        if !metadata.is_file()
            || metadata.len() > MAX_FILE_BYTES
            || *total + metadata.len() > MAX_TOTAL_BYTES
            || files.len() >= MAX_FILES
        {
            return Err(BootstrapError::AssetLimit);
        }
        let key = path
            .strip_prefix(root)
            .map_err(|_| BootstrapError::InvalidAssets)?
            .components()
            .map(|p| p.as_os_str().to_str().ok_or(BootstrapError::InvalidAssets))
            .collect::<Result<Vec<_>, _>>()?
            .join("/");
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|e| BootstrapError::io("read overlay asset", e))?;
        if bytes.len() as u64 > MAX_FILE_BYTES || *total + bytes.len() as u64 > MAX_TOTAL_BYTES {
            return Err(BootstrapError::AssetLimit);
        }
        *total += bytes.len() as u64;
        files.insert(
            key,
            Asset {
                bytes: bytes.into(),
                mime,
            },
        );
    }
    Ok(())
}
