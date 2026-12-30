use forge_core::{forge_home, Result};
use std::fs;
use std::path::PathBuf;

/// Package cache directory (`<forge_home>/pkg/cache`).
pub fn cache_dir() -> Result<PathBuf> {
    Ok(forge_home()?.join("pkg").join("cache"))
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
