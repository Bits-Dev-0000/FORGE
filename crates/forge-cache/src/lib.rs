use forge_core::{forge_home, Result};
use std::fs;
use std::path::PathBuf;

/// Package cache directory (`<forge_home>/pkg/cache`).
pub fn cache_dir() -> Result<PathBuf> {
    Ok(forge_home()?.join("pkg").join("cache"))
}

/// Store package bytes under `cache_dir()/<hex checksum>` and return the file path.
pub fn store(checksum: &str, bytes: &[u8]) -> Result<PathBuf> {
    let dir = cache_dir()?;
    fs::create_dir_all(&dir)?;
    let hex = checksum.strip_prefix("sha256:").unwrap_or(checksum);
    let path = dir.join(hex);
    if !path.exists() {
        fs::write(&path, bytes)?;
    }
    Ok(path)
}

/// Remove the package cache if present. Returns whether anything was removed.
pub fn clean() -> Result<bool> {
    let dir = cache_dir()?;
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
        Ok(true)
    } else {
        Ok(false)
    }
}
