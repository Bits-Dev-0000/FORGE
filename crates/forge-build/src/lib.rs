use forge_config::Manifest;
use forge_core::{sha256_hex, Error, Result};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

const CACHEDIR_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag created by Forge.\n";

/// Recursively collect `.emb` files, skipping `target`, `.git`, and `.forge`.
pub fn emb_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    collect(root, &mut out)?;
    out.sort();
    Ok(out)
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if matches!(name.as_ref(), "target" | ".git" | ".forge") || name.starts_with('.') {
                continue;
            }
            collect(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "emb") {
            out.push(path);
        }
    }
    Ok(())
}

fn rel(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir).unwrap_or(path).display().to_string().replace('\\', "/")
}

fn exe_name(stem: &str) -> String {
    format!("{stem}{}", env::consts::EXE_SUFFIX)
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Locate the real `emberc`: `EMBERC`, then `PATH`, then nearby `EMBER` builds.
pub fn find_emberc() -> Result<PathBuf> {
    if let Some(p) = env::var_os("EMBERC") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Ok(p);
        }
        return Err(Error(format!("EMBERC points to `{}`, which is not a file", p.display())));
    }
    let name = exe_name("emberc");
    if let Some(p) = find_on_path(&name) {
        return Ok(p);
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join(&name).is_file() {
                return Ok(dir.join(&name));
            }
            roots.extend(dir.ancestors().map(Path::to_path_buf));
        }
    }
    if let Ok(cwd) = env::current_dir() {
        roots.extend(cwd.ancestors().map(Path::to_path_buf));
    }
    for root in roots {
        for profile in ["release", "debug"] {
            let candidate = root.join("EMBER").join("target").join(profile).join(&name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(Error(
        "cannot find `emberc`; build EMBER or set EMBERC to emberc.exe".into(),
    ))
}

/// Remove ANSI color escapes so captured output can be parsed safely.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn use_terminal_color() -> bool {
    match env::var("FORGE_COLOR").ok().as_deref() {
        Some("always") | Some("1") => return true,
        Some("never") | Some("0") => return false,
        _ => {}
    }
    if env::var_os("NO_COLOR").map_or(false, |v| !v.is_empty()) {
        return false;
    }
    std::io::stdout().is_terminal()
}

/// Captured `emberc` output is not attached to a terminal, so `emberc` turns
/// color off by default. Force color unless the user disabled it.
fn force_emberc_color(cmd: &mut Command) {
    let no_color = env::var_os("NO_COLOR").map_or(false, |v| !v.is_empty());
    let explicit = env::var("EMBER_COLOR").is_ok();
    if !no_color && !explicit {
        cmd.env("EMBER_COLOR", "always");
    }
}

/// Point `emberc` at unpacked project packages in `.forge/deps`.
fn apply_deps_env(cmd: &mut Command, dir: &Path) {
    let deps = dir.join(".forge").join("deps");
    if deps.is_dir() {
        if let Ok(paths) = env::join_paths([&deps]) {
            cmd.env("EMBER_DEPS", paths);
        }
    }
}

fn run_emberc(dir: &Path, args: &[&std::ffi::OsStr]) -> Result<()> {
    let emberc = find_emberc()?;
    let mut cmd = Command::new(&emberc);
    cmd.args(args);
    apply_deps_env(&mut cmd, dir);
    let status = cmd.status()?;
    if !status.success() {
        let code = status.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".into());
        return Err(Error(format!("emberc failed (exit {code})")));
    }
    Ok(())
}

/// Type-check the entry file with the real `emberc`.
pub fn check(dir: &Path, manifest: &Manifest) -> Result<()> {
    let entry = dir.join(&manifest.build.entry);
    if !entry.is_file() {
        return Err(Error(format!("entry file `{}` not found", manifest.build.entry)));
    }
    let entry: OsString = entry.into_os_string();
    run_emberc(dir, &[std::ffi::OsStr::new("check"), entry.as_os_str()])
}

/// Fingerprint of all build inputs: sources, entry, optimization, package
/// metadata, and the `emberc` binary (path, size, mtime).
fn build_fingerprint(dir: &Path, manifest: &Manifest, emberc: &Path) -> Result<(String, Vec<String>)> {
    let mut files = emb_files(dir)?;
    let deps = dir.join(".forge").join("deps");
    if deps.is_dir() {
        files.extend(emb_files(&deps)?);
    }
    let mut names = Vec::with_capacity(files.len());
    let mut data = Vec::new();
    data.extend_from_slice(manifest.package.name.as_bytes());
    data.push(0);
    data.extend_from_slice(manifest.package.version.as_bytes());
    data.push(0);
    data.extend_from_slice(manifest.build.entry.as_bytes());
    data.push(0);
    data.extend_from_slice(manifest.build.optimization.as_bytes());
    data.push(0);
    data.extend_from_slice(emberc.to_string_lossy().as_bytes());
    data.push(0);
    if let Ok(m) = fs::metadata(emberc) {
        data.extend_from_slice(&m.len().to_le_bytes());
        if let Some(t) = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()) {
            data.extend_from_slice(&t.as_nanos().to_le_bytes());
        }
    }
    for path in &files {
        let name = rel(dir, path);
        data.extend_from_slice(name.as_bytes());
        data.push(0);
        let bytes = fs::read(path)?;
        data.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        data.extend_from_slice(&bytes);
        names.push(name);
    }
    Ok((sha256_hex(&data), names))
}

/// Compile the entry file with `emberc` to `target/<optimization>/<name><EXE_SUFFIX>`.
///
/// The build is incremental: `target/.fingerprint/` stores the hash of every
/// input, and when it still matches and the outputs exist, `emberc` is not run.
/// Returns `(artifact_path, was_fresh)`.
pub fn build_cached(dir: &Path, manifest: &Manifest) -> Result<(PathBuf, bool)> {
    let entry = dir.join(&manifest.build.entry);
    if !entry.is_file() {
        return Err(Error(format!("entry file `{}` not found", manifest.build.entry)));
    }
    let emberc = find_emberc()?;
    let target = dir.join("target");
    let out_dir = target.join(&manifest.build.optimization);
    let deps_dir = target.join("deps");
    let fp_dir = target.join(".fingerprint");
    fs::create_dir_all(&out_dir)?;
    fs::create_dir_all(&deps_dir)?;
    fs::create_dir_all(&fp_dir)?;
    let tag = target.join("CACHEDIR.TAG");
    if !tag.exists() {
        fs::write(&tag, CACHEDIR_TAG)?;
    }

    let name = &manifest.package.name;
    let (fp, sources) = build_fingerprint(dir, manifest, &emberc)?;
    let short = &fp[..16];
    let exe = out_dir.join(exe_name(name));
    let dep = deps_dir.join(format!("{name}-{short}{}", env::consts::EXE_SUFFIX));
    let fp_file = fp_dir.join(format!("{name}-{short}.json"));

    if fp_file.is_file() && exe.is_file() && dep.is_file() {
        return Ok((exe, true));
    }

    let entry = entry.into_os_string();
    let exe_arg = exe.as_os_str().to_os_string();
    run_emberc(
        dir,
        &[
            std::ffi::OsStr::new("build"),
            entry.as_os_str(),
            std::ffi::OsStr::new("-o"),
            exe_arg.as_os_str(),
        ],
    )?;

    fs::copy(&exe, &dep)?;

    // Remove stale entries for this package from earlier builds.
    for dir in [&deps_dir, &fp_dir] {
        remove_stale(dir, &format!("{name}-"), &[&dep, &fp_file]);
    }

    let exe_size = fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    let srcs: Vec<String> = sources.iter().map(|s| format!("\"{s}\"")).collect();
    let json = format!(
        "{{\n  \"package\": \"{name}\",\n  \"version\": \"{}\",\n  \"entry\": \"{}\",\n  \"optimization\": \"{}\",\n  \"hash\": \"{fp}\",\n  \"emberc\": \"{}\",\n  \"artifact_size\": {exe_size},\n  \"sources\": [{}]\n}}\n",
        manifest.package.version,
        manifest.build.entry.replace('\\', "/"),
        manifest.build.optimization,
        emberc.to_string_lossy().replace('\\', "/"),
        srcs.join(", "),
    );
    fs::write(&fp_file, json)?;
    Ok((exe, false))
}

/// Delete files in `dir` whose name starts with `prefix`, except `keep`.
fn remove_stale(dir: &Path, prefix: &str, keep: &[&Path]) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(prefix) && !keep.contains(&path.as_path()) {
            let _ = fs::remove_file(path);
        }
    }
}

/// Compile the entry file with `emberc` to `target/<optimization>/<name><EXE_SUFFIX>`.
pub fn build(dir: &Path, manifest: &Manifest) -> Result<PathBuf> {
    build_cached(dir, manifest).map(|(exe, _)| exe)
}

/// Build with `emberc`, then execute the produced binary in the project directory.
pub fn run(dir: &Path, manifest: &Manifest) -> Result<()> {
    let exe = build(dir, manifest)?;
    let status = Command::new(&exe).current_dir(dir).status()?;
    if !status.success() {
        let code = status.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".into());
        return Err(Error(format!("program exited with status {code}")));
    }
    Ok(())
}

/// Run every zero-argument `test_*` function in `tests/**/*.emb` with
/// `emberc test` (the real Ember parser, type checker and code generator).
/// Returns (passed, failed).
pub fn test(dir: &Path, manifest: &Manifest) -> Result<(usize, usize)> {
    let _ = manifest;
    let tests_dir = dir.join("tests");
    if !tests_dir.is_dir() {
        return Ok((0, 0));
    }
    let files = emb_files(&tests_dir)?;
    if files.is_empty() {
        return Ok((0, 0));
    }
    let emberc = find_emberc()?;
    let rels: Vec<String> = files.iter().map(|p| rel(dir, p)).collect();
    let mut cmd = Command::new(&emberc);
    cmd.current_dir(dir).arg("test").args(&rels);
    apply_deps_env(&mut cmd, dir);
    force_emberc_color(&mut cmd);
    let output = cmd.output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut passed = 0usize;
    let mut failed = 0usize;
    for line in stdout.lines() {
        let plain = strip_ansi(line);
        if plain.starts_with("test ") && plain.ends_with(" ... ok") {
            passed += 1;
        } else if plain.starts_with("test ") && plain.contains(" ... FAILED") {
            failed += 1;
        }
    }
    print!("{stdout}");
    eprint!("{stderr}");
    if !output.status.success() && passed + failed == 0 {
        let code = output
            .status
            .code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "signal".into());
        return Err(Error(format!("emberc test failed (exit {code})")));
    }
    println!();
    let status = if failed == 0 { "ok" } else { "FAILED" };
    if use_terminal_color() {
        let color = if failed == 0 { "32" } else { "31" };
        println!(
            "test result: \x1b[1;{color}m{status}\x1b[0m. {passed} passed; {failed} failed"
        );
    } else {
        println!("test result: {status}. {passed} passed; {failed} failed");
    }
    Ok((passed, failed))
}

/// Rewrite all `.emb` files in canonical format with `emberc fmt` (the real
/// Ember parser and formatter). Returns `(files, changed, skipped)`.
/// Files that do not parse are left unchanged and reported as skipped.
pub fn format_project(dir: &Path) -> Result<(usize, usize, usize)> {
    let files = emb_files(dir)?;
    if files.is_empty() {
        return Ok((0, 0, 0));
    }
    let before: Vec<String> = files
        .iter()
        .map(|p| fs::read_to_string(p))
        .collect::<std::io::Result<Vec<_>>>()?;
    let emberc = find_emberc()?;
    let mut cmd = Command::new(&emberc);
    cmd.arg("fmt").arg("--write");
    for path in &files {
        cmd.arg(path);
    }
    force_emberc_color(&mut cmd);
    let output = cmd.output()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    eprint!("{stderr}");
    if !output.status.success() {
        let code = output
            .status
            .code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "signal".into());
        return Err(Error(format!("emberc fmt failed (exit {code})")));
    }
    let skipped = stderr
        .lines()
        .filter(|l| strip_ansi(l).starts_with("warning: "))
        .count();
    let mut changed = 0;
    for (path, old) in files.iter().zip(before.iter()) {
        if fs::read_to_string(path)? != *old {
            changed += 1;
        }
    }
    Ok((files.len(), changed, skipped))
}

/// Generate markdown API docs from `///` comments into `target/doc/index.md`,
/// using `emberc doc` (the real Ember parser).
pub fn doc(dir: &Path, manifest: &Manifest) -> Result<PathBuf> {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", manifest.package.name));
    if let Some(desc) = &manifest.package.description {
        out.push_str(&format!("{desc}\n\n"));
    }
    out.push_str(&format!(
        "Version {} - edition {}\n\n",
        manifest.package.version, manifest.package.edition
    ));

    let modules: Vec<PathBuf> = if dir.join(&manifest.build.entry).is_file() {
        let mut m = vec![dir.join(&manifest.build.entry)];
        for p in emb_files(&dir.join("src"))? {
            if p != m[0] {
                m.push(p);
            }
        }
        m
    } else {
        emb_files(&dir.join("src"))?
    };

    if !modules.is_empty() {
        let emberc = find_emberc()?;
        let rels: Vec<String> = modules.iter().map(|p| rel(dir, p)).collect();
        let mut cmd = Command::new(&emberc);
        cmd.current_dir(dir).arg("doc").args(&rels);
        apply_deps_env(&mut cmd, dir);
        force_emberc_color(&mut cmd);
        let output = cmd.output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let code = output
                .status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".into());
            return Err(Error(format!(
                "emberc doc failed (exit {code})\n{}",
                stderr.trim_end()
            )));
        }
        out.push_str(&String::from_utf8_lossy(&output.stdout));
    }

    let doc_dir = dir.join("target").join("doc");
    fs::create_dir_all(&doc_dir)?;
    let path = doc_dir.join("index.md");
    fs::write(&path, out)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "forge-build-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn tests_run_through_emberc() {
        let dir = temp_dir("tests");
        fs::create_dir_all(dir.join("tests")).expect("create tests dir");
        fs::write(
            dir.join("Forge.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2026\"\ndescription = \"test\"\n\n[build]\nentry = \"src/main.emb\"\ntarget = \"native\"\noptimization = \"development\"\n",
        )
        .expect("write manifest");
        fs::write(
            dir.join("tests").join("basic.emb"),
            "fn test_ok() {\n    assert(1 + 1 == 2)\n}\n\nfn test_bad() {\n    assert(1 == 2, \"nope\")\n}\n",
        )
        .expect("write test file");
        let manifest = Manifest::load(&dir).expect("load manifest");
        let (passed, failed) = test(&dir, &manifest).expect("run tests");
        assert_eq!((passed, failed), (1, 1));
        fs::remove_dir_all(&dir).expect("remove temp dir");
    }

    #[test]
    fn docs_and_tests_share_the_real_parser() {
        let dir = temp_dir("doc");
        fs::create_dir_all(dir.join("src")).expect("create src");
        fs::write(
            dir.join("Forge.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2026\"\ndescription = \"test\"\n\n[build]\nentry = \"src/main.emb\"\ntarget = \"native\"\noptimization = \"development\"\n",
        )
        .expect("write manifest");
        fs::write(
            dir.join("src").join("main.emb"),
            "/// Greets a reader.\nfn hello(name: String) -> String {\n    return \"hi \" + name\n}\n\nfn main() {\n    for i in 0..2 {\n        print(i)\n    }\n}\n",
        )
        .expect("write main");
        let manifest = Manifest::load(&dir).expect("load manifest");
        let path = doc(&dir, &manifest).expect("generate docs");
        let text = fs::read_to_string(path).expect("read docs");
        assert!(text.contains("### `fn hello(name: String) -> String`"));
        assert!(text.contains("Greets a reader."));
        fs::remove_dir_all(&dir).expect("remove temp dir");
    }
}
