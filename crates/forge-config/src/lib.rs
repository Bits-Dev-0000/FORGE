use forge_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const MANIFEST_FILE: &str = "forge.toml";
pub const LOCKFILE: &str = "forge.lock";

#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub package: Package,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    #[serde(default)]
    pub build: Build,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub edition: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Build {
    pub entry: String,
    pub target: String,
    pub optimization: String,
}

impl Default for Build {
    fn default() -> Self {
        Build {
            entry: "src/main.emb".into(),
            target: "native".into(),
            optimization: "development".into(),
        }
    }
}

impl Manifest {
    pub fn load(dir: &Path) -> Result<Manifest> {
        let path = dir.join(MANIFEST_FILE);
        let text = fs::read_to_string(&path)
            .map_err(|e| Error(format!("cannot read {}: {e}", path.display())))?;
        let manifest: Manifest = toml::from_str(&text)
            .map_err(|e| Error(format!("invalid {}: {e}", path.display())))?;
        manifest
            .validate()
            .map_err(|e| Error(format!("invalid {}: {e}", path.display())))?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<()> {
        validate_name(&self.package.name)?;
        validate_version(&self.package.version)?;
        if self.package.edition.is_empty() {
            return Err(Error("package.edition must not be empty".into()));
        }
        Ok(())
    }

    /// Write the manifest back to `<dir>/forge.toml`.
    pub fn save(&self, dir: &Path) -> Result<()> {
        let text = toml::to_string_pretty(self)
            .map_err(|e| Error(format!("cannot serialize manifest: {e}")))?;
        fs::write(dir.join(MANIFEST_FILE), text)
            .map_err(|e| Error(format!("cannot write {}: {e}", dir.join(MANIFEST_FILE).display())))
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Lockfile {
    pub lock_version: u32,
    #[serde(default)]
    pub package: Vec<LockedPackage>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LockedPackage {
    pub name: String,
    pub version: String,
    pub source: String,
    pub checksum: String,
}

impl Lockfile {
    /// Load `<dir>/forge.lock`; returns `Ok(None)` when the file does not exist.
    pub fn load(dir: &Path) -> Result<Option<Lockfile>> {
        let path = dir.join(LOCKFILE);
        if !path.is_file() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path)
            .map_err(|e| Error(format!("cannot read {}: {e}", path.display())))?;
        let lock: Lockfile = toml::from_str(&text)
            .map_err(|e| Error(format!("invalid {}: {e}", path.display())))?;
        Ok(Some(lock))
    }

    /// Write the lockfile to `<dir>/forge.lock`.
    pub fn save(&self, dir: &Path) -> Result<()> {
        let text = toml::to_string_pretty(self)
            .map_err(|e| Error(format!("cannot serialize lockfile: {e}")))?;
        fs::write(dir.join(LOCKFILE), text)
            .map_err(|e| Error(format!("cannot write {}: {e}", dir.join(LOCKFILE).display())))
    }
}

/// Lowercase letters, digits, `-`, `_`; must start with a letter.
pub fn validate_name(name: &str) -> Result<()> {
    let ok = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(Error(format!(
            "invalid package name `{name}`: use lowercase letters, digits, `-` or `_`, starting with a letter"
        )))
    }
}

/// `MAJOR.MINOR.PATCH` with an optional `-prerelease` / `+build` suffix.
pub fn validate_version(version: &str) -> Result<()> {
    let core = version.split(['-', '+']).next().unwrap_or("");
    let parts: Vec<&str> = core.split('.').collect();
    let numeric = parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if numeric {
        Ok(())
    } else {
        Err(Error(format!(
            "invalid version `{version}`: expected MAJOR.MINOR.PATCH"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_validates_manifest() {
        let m: Manifest = toml::from_str(
            r#"
            [package]
            name = "hello-ember"
            version = "0.1.0"
            edition = "2026"

            [dependencies]
            serde = "^1.0"
            "#,
        )
        .unwrap();
        m.validate().unwrap();
        assert_eq!(m.build.entry, "src/main.emb");
        assert_eq!(m.dependencies["serde"], "^1.0");
    }

    #[test]
    fn rejects_bad_names_and_versions() {
        assert!(validate_name("hello-ember").is_ok());
        assert!(validate_name("Hello").is_err());
        assert!(validate_name("-bad").is_err());
        assert!(validate_version("1.2.3").is_ok());
        assert!(validate_version("1.2.3-rc.1").is_ok());
        assert!(validate_version("1.2").is_err());
        assert!(validate_version("v1.2.3").is_err());
    }
}
