use forge_config::{validate_name, MANIFEST_FILE};
use forge_core::{Error, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// `.gitignore` written by `new`/`init` when the file does not exist yet.
pub const GITIGNORE: &str = "# Build output\n/target/\n\n# Installed packages\n.forge/\n";

/// Starter entry program written by `new`/`init`.
pub fn render_main(name: &str) -> String {
    format!("fn main() {{\n    print(\"Hello from {name}!\");\n}}\n")
}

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

/// Create `<parent>/<name>` with a manifest, `src/main.emb`, `.gitignore`, and a git repo.
/// Returns the project directory.
pub fn create(parent: &Path, name: &str) -> Result<PathBuf> {
    validate_name(name)?;
    let dir = parent.join(name);
    if dir.exists() {
        return Err(Error(format!("`{}` already exists", dir.display())));
    }
    write_project(&dir, name)?;
    init_git(&dir);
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
    write_project(dir, name)?;
    init_git(dir);
    Ok(())
}

fn write_project(dir: &Path, name: &str) -> Result<()> {
    fs::create_dir_all(dir.join("src"))
        .map_err(|e| Error(format!("cannot create {}: {e}", dir.display())))?;
    fs::write(dir.join(MANIFEST_FILE), render_manifest(name))?;
    fs::write(dir.join("src").join("main.emb"), render_main(name))?;
    let gitignore = dir.join(".gitignore");
    if !gitignore.exists() {
        fs::write(gitignore, GITIGNORE)?;
    }
    Ok(())
}

/// Run `git init` when the directory is not already a repository.
/// Missing `git` is not an error; the project files are still created.
fn init_git(dir: &Path) {
    if dir.join(".git").exists() {
        return;
    }
    let ok = Command::new("git")
        .arg("init")
        .arg("-q")
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        println!("Initialized git repository in {}", dir.display());
    }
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
        assert!(dir.join("Forge.toml").exists());
        let gitignore = fs::read_to_string(dir.join(".gitignore")).unwrap();
        assert!(gitignore.contains("/target/"));
        let main = fs::read_to_string(dir.join("src").join("main.emb")).unwrap();
        assert!(main.contains("print(\"Hello from hello-ember!\")"), "unexpected main.emb: {main}");
        assert!(create(&parent, "hello-ember").is_err());

        fs::remove_dir_all(&parent).unwrap();
    }
}
