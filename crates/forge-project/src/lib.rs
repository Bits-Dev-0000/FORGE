use forge_config::{validate_name, MANIFEST_FILE};
use forge_core::{Error, Result};
use std::fs;
use std::path::{Path, PathBuf};

const MAIN_EMB: &str = "// Ember entry point\n";

pub fn render_manifest(name: &str) -> String {
    format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2026"
description = "My Ember application"

[build]
entry = "src/main.emb"
target = "native"
optimization = "development"
"#
    )
}

/// Create `<parent>/<name>` with a manifest and `src/main.emb`. Returns the project directory.
pub fn create(parent: &Path, name: &str) -> Result<PathBuf> {
    validate_name(name)?;
    let dir = parent.join(name);
    if dir.exists() {
        return Err(Error(format!("`{}` already exists", dir.display())));
    }
    write_project(&dir, name)?;
    Ok(dir)
}

/// Initialize a project in an existing directory.
pub fn init(dir: &Path, name: &str) -> Result<()> {
    validate_name(name)?;
    if dir.join(MANIFEST_FILE).exists() {
        return Err(Error(format!(
            "`{}` already exists",
            dir.join(MANIFEST_FILE).display()
        )));
    }
    write_project(dir, name)
}

fn write_project(dir: &Path, name: &str) -> Result<()> {
    fs::create_dir_all(dir.join("src"))
        .map_err(|e| Error(format!("cannot create {}: {e}", dir.display())))?;
    fs::write(dir.join(MANIFEST_FILE), render_manifest(name))?;
    fs::write(dir.join("src").join("main.emb"), MAIN_EMB)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_project_layout() {
        let parent = std::env::temp_dir().join(format!("forge-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&parent);
        fs::create_dir_all(&parent).unwrap();

        let dir = create(&parent, "hello-ember").unwrap();
        assert!(dir.join("forge.toml").exists());
        assert!(dir.join("src").join("main.emb").exists());
        assert!(create(&parent, "hello-ember").is_err());

        fs::remove_dir_all(&parent).unwrap();
    }
}
