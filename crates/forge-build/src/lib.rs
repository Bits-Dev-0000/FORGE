pub mod eval;
pub mod fmt;
pub mod lexer;
pub mod parser;

use forge_config::Manifest;
use forge_core::{sha256_hex, Error, Result};
use parser::{Item, Module};
use std::env;
use std::ffi::OsString;
use std::fs;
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

pub fn parse_file(path: &Path) -> Result<Module> {
    let src = fs::read_to_string(path)
        .map_err(|e| Error(format!("cannot read {}: {e}", path.display())))?;
    parser::parse(&src).map_err(|e| Error(format!("{}: {e}", path.display())))
}

/// Parse the source; succeeds if it is syntactically valid.
pub fn check_source(src: &str) -> Result<()> {
    parser::parse(src).map(|_| ())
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

fn run_emberc(args: &[&std::ffi::OsStr]) -> Result<()> {
    let emberc = find_emberc()?;
    let status = Command::new(&emberc).args(args).status()?;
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
    run_emberc(&[std::ffi::OsStr::new("check"), entry.as_os_str()])
}

/// Fingerprint of all build inputs: sources, entry, optimization, package
/// metadata, and the `emberc` binary (path, size, mtime).
fn build_fingerprint(dir: &Path, manifest: &Manifest, emberc: &Path) -> Result<(String, Vec<String>)> {
    let files = emb_files(dir)?;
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
    run_emberc(&[
        std::ffi::OsStr::new("build"),
        entry.as_os_str(),
        std::ffi::OsStr::new("-o"),
        exe_arg.as_os_str(),
    ])?;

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

/// Run every `fn test_*` in `tests/**/*.emb`. Returns (passed, failed).
pub fn test(dir: &Path, manifest: &Manifest) -> Result<(usize, usize)> {
    let _ = manifest;
    let tests_dir = dir.join("tests");
    if !tests_dir.is_dir() {
        return Ok((0, 0));
    }
    let mut passed = 0;
    let mut failed = 0;
    for path in emb_files(&tests_dir)? {
        let module = parse_file(&path)?;
        let file = rel(dir, &path);
        for name in eval::test_functions(&module) {
            match eval::run_function(&module, &name) {
                Ok(()) => {
                    println!("test {file}::{name} ... ok");
                    passed += 1;
                }
                Err(e) => {
                    println!("test {file}::{name} ... FAILED: {e}");
                    failed += 1;
                }
            }
        }
    }
    println!();
    println!("test result: {}. {passed} passed; {failed} failed", if failed == 0 { "ok" } else { "FAILED" });
    Ok((passed, failed))
}

/// Rewrite all `.emb` files in canonical format. Returns `(files, changed, skipped)`.
/// Files that use syntax outside the built-in subset are left unchanged and
/// reported as skipped instead of failing the whole command.
pub fn format_project(dir: &Path) -> Result<(usize, usize, usize)> {
    let files = emb_files(dir)?;
    let mut changed = 0;
    let mut skipped = 0;
    for path in &files {
        let src = fs::read_to_string(path)?;
        let module = match parser::parse(&src) {
            Ok(module) => module,
            Err(e) => {
                eprintln!("warning: {}: skipped, {e}", path.display());
                skipped += 1;
                continue;
            }
        };
        let formatted = fmt::format_module(&module);
        if formatted != src {
            fs::write(path, formatted)?;
            changed += 1;
        }
    }
    Ok((files.len(), changed, skipped))
}

/// Generate markdown API docs from `///` comments into `target/doc/index.md`.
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

    for path in modules {
        let module = parse_file(&path)?;
        let fns: Vec<_> = module
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Fn(f) => Some(f),
                _ => None,
            })
            .collect();
        out.push_str(&format!("## `{}`\n\n", rel(dir, &path)));
        if fns.is_empty() {
            out.push_str("_No functions._\n\n");
            continue;
        }
        for f in fns {
            out.push_str(&format!("### `fn {}({})`\n\n", f.name, f.params.join(", ")));
            if f.doc.is_empty() {
                out.push_str("_No documentation._\n\n");
            } else {
                for line in &f.doc {
                    out.push_str(&format!("{line}\n"));
                }
                out.push('\n');
            }
        }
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

    #[test]
    fn runs_and_formats_a_program() {
        let src = "fn add(a, b) {\n    return a + b;\n}\n\nfn main() {\n    let x = add(1, 2);\n    assert(x == 3);\n    print(\"hi\");\n}\n";
        let m = parser::parse(src).unwrap();
        eval::run_main(&m).unwrap();
        assert_eq!(fmt::format_module(&m), src);
    }

    #[test]
    fn reports_parse_and_runtime_errors() {
        assert!(parser::parse("fn main( {").is_err());
        let m = parser::parse("fn main() { let x = 1; if x { } }").unwrap();
        assert!(eval::run_main(&m).is_err());
    }
}
