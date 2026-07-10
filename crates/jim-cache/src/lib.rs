use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CacheError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiscoveryCache {
    pub jim_version: String,
    pub fingerprint: String,
    pub hits: Vec<CachedHit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedHit {
    pub kind: String,
    pub command: String,
    pub source: String,
}

pub fn cache_dir(root: &Path) -> PathBuf {
    root.join(".jim").join("cache")
}

pub fn discovery_cache_path(root: &Path) -> PathBuf {
    cache_dir(root).join("discovery.json")
}

pub fn fingerprint(paths: &[&Path]) -> Result<String, CacheError> {
    let mut hasher = Sha256::new();
    for path in paths {
        hasher.update(path.to_string_lossy().as_bytes());
        if path.is_file() {
            let bytes = fs::read(path)?;
            hasher.update(&bytes);
            if let Ok(meta) = fs::metadata(path)
                && let Ok(modified) = meta.modified()
                && let Ok(duration) = modified.duration_since(std::time::UNIX_EPOCH)
            {
                hasher.update(duration.as_secs().to_le_bytes());
            }
        } else if path.is_dir() {
            hasher.update(b"dir");
        } else {
            hasher.update(b"missing");
        }
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn load_discovery(root: &Path) -> Result<Option<DiscoveryCache>, CacheError> {
    let path = discovery_cache_path(root);
    if !path.exists() {
        return Ok(None);
    }
    let data = fs::read_to_string(path)?;
    Ok(Some(serde_json::from_str(&data)?))
}

pub fn save_discovery(root: &Path, cache: &DiscoveryCache) -> Result<(), CacheError> {
    let dir = cache_dir(root);
    fs::create_dir_all(&dir)?;
    let path = discovery_cache_path(root);
    let data = serde_json::to_string_pretty(cache)?;
    fs::write(path, data)?;
    Ok(())
}

pub fn clear(root: &Path) -> Result<(), CacheError> {
    let dir = cache_dir(root);
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}
