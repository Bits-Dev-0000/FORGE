use sha2::{Digest, Sha256};
use std::env;
use std::fmt;
use std::path::PathBuf;

#[derive(Debug)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Root of the Forge global directory (`~/.forge`, overridable via `FORGE_HOME`).
pub fn forge_home() -> Result<PathBuf> {
    if let Some(p) = env::var_os("FORGE_HOME") {
        return Ok(PathBuf::from(p));
    }
    let base = env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .ok_or_else(|| Error("cannot determine home directory".into()))?;
    Ok(PathBuf::from(base).join(".forge"))
}

/// Lowercase hex SHA-256 digest of `bytes` (without the `sha256:` prefix).
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}
