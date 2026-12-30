pub mod eval;
pub mod fmt;
pub mod lexer;
pub mod parser;

use forge_config::Manifest;
use forge_core::{Error, Result};
use parser::{Item, Module};
use std::fs;
use std::path::{Path, PathBuf};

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

/// Validate sources and write a build artifact to `target/<optimization>/<name>.artifact`.
pub fn build(dir: &Path, manifest: &Manifest) -> Result<PathBuf> {
    let entry = dir.join(&manifest.build.entry);
    if !entry.is_file() {
        return Err(Error(format!("entry file `{}` not found", manifest.build.entry)));
    }
    let entry_module = parse_file(&entry)?;
    if !entry_module.items.iter().any(|i| matches!(i, Item::Fn(f) if f.name == "main")) {
        return Err(Error(format!(
            "{}: no `main` function found",
            manifest.build.entry
        )));
    }

    let mut files = vec![rel(dir, &entry)];
    for path in emb_files(&dir.join("src"))? {
        parse_file(&path)?;
        let r = rel(dir, &path);
        if !files.contains(&r) {
            files.push(r);
        }
    }

    let out_dir = dir.join("target").join(&manifest.build.optimization);
    fs::create_dir_all(&out_dir)?;
    let artifact = out_dir.join(format!("{}.artifact", manifest.package.name));
    let body = format!(
        "forge-artifact-v1\nname={}\nversion={}\nentry={}\ntarget={}\nfiles={}\n",
        manifest.package.name,
        manifest.package.version,
        manifest.build.entry,
        manifest.build.target,
        files.join(",")
    );
    fs::write(&artifact, body)?;
    Ok(artifact)
}

/// Build, then execute the entry file's `main` function.
pub fn run(dir: &Path, manifest: &Manifest) -> Result<()> {
    build(dir, manifest)?;
    let entry = dir.join(&manifest.build.entry);
    let module = parse_file(&entry)?;
    eval::run_main(&module).map_err(|e| Error(format!("runtime error: {e}")))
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

/// Rewrite all `.emb` files in canonical format. Returns `(files, changed)`.
pub fn format_project(dir: &Path) -> Result<(usize, usize)> {
    let files = emb_files(dir)?;
    let mut changed = 0;
    for path in &files {
        let src = fs::read_to_string(path)?;
        let module = parser::parse(&src)
            .map_err(|e| Error(format!("{}: {e}", path.display())))?;
        let formatted = fmt::format_module(&module);
        if formatted != src {
            fs::write(path, formatted)?;
            changed += 1;
        }
    }
    Ok((files.len(), changed))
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
