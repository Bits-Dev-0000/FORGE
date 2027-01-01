use clap::{Parser, Subcommand};
use forge_config::Manifest;
use forge_core::{Error, Result};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

fn use_color() -> bool {
    match std::env::var("FORGE_COLOR").ok().as_deref() {
        Some("always") | Some("1") => return true,
        Some("never") | Some("0") => return false,
        _ => {}
    }
    if std::env::var_os("NO_COLOR").map_or(false, |v| !v.is_empty()) {
        return false;
    }
    std::io::stderr().is_terminal()
}

#[derive(Parser)]
#[command(name = "forge", version, about = "The official Ember toolchain")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a new Ember project
    New { name: String },
    /// Initialize a project in the current directory
    Init,
    /// Validate the project manifest and entry file
    Check,
    /// Build the project
    Build,
    /// Build and run the project
    Run,
    /// Run project tests
    Test,
    /// Format Ember source files
    Fmt,
    /// Generate project documentation
    Doc,
    /// Remove build artifacts
    Clean,
    /// Add a dependency
    Add { package: String },
    /// Publish the package in the current directory to the registry
    Publish,
    /// Delete a package or one version from the registry
    Delete { package: String },
    /// Remove a dependency
    Remove { package: String },
    /// Install dependencies
    Install,
    /// Update dependencies
    Update,
    /// Search the registry
    Search { query: String },
    /// Show package information
    Info { package: String },
    /// Show the dependency tree
    Tree,
    /// Inspect or clean the package cache
    Cache {
        #[command(subcommand)]
        command: CacheCommand,
    },
    /// Manage the package registry
    Registry {
        #[command(subcommand)]
        command: RegistryCommand,
    },
}

#[derive(Subcommand)]
enum RegistryCommand {
    /// Set the registry URL (hosted HTTP registry or git registry URL)
    Sync { url: String },
}

#[derive(Subcommand)]
enum CacheCommand {
    /// Print the package cache directory
    Path,
    /// Delete the package cache
    Clean,
}

/// Print a success line with a green check when color is on.
fn print_ok(message: &str) {
    if use_color() {
        println!("  \x1b[1;32m✓\x1b[0m {message}");
    } else {
        println!("  ✓ {message}");
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;

    match cli.command {
        Command::New { name } => {
            let dir = forge_project::create(&cwd, &name)?;
            println!("Created Ember project `{name}` at {}", dir.display());
            println!("  cd {name}");
            println!("  forge run");
        }
        Command::Init => {
            let name = cwd
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| Error("cannot determine directory name; use `forge new <name>`".into()))?
                .to_string();
            forge_project::init(&cwd, &name)?;
            println!("Initialized Ember project `{name}`");
        }
        Command::Check => {
            let manifest = Manifest::load(&cwd)?;
            forge_build::check(&cwd, &manifest)?;
            println!(
                "Checked {} {}: ok ({} dependencies)",
                manifest.package.name,
                manifest.package.version,
                manifest.dependencies.len()
            );
        }
        Command::Build => {
            let manifest = Manifest::load(&cwd)?;
            let (artifact, fresh) = forge_build::build_cached(&cwd, &manifest)?;
            let shown = artifact.strip_prefix(&cwd).unwrap_or(&artifact);
            println!(
                "{} {} v{} -> {}",
                if fresh { "Fresh" } else { "Built" },
                manifest.package.name,
                manifest.package.version,
                shown.display()
            );
        }
        Command::Run => {
            let manifest = Manifest::load(&cwd)?;
            forge_build::run(&cwd, &manifest)?;
        }
        Command::Test => {
            let manifest = Manifest::load(&cwd)?;
            let (passed, failed) = forge_build::test(&cwd, &manifest)?;
            if passed + failed == 0 {
                println!("no tests found");
            } else if failed > 0 {
                return Err(Error(format!("{failed} test(s) failed")));
            }
        }
        Command::Fmt => {
            let (files, changed, skipped) = forge_build::format_project(&cwd)?;
            if skipped > 0 {
                println!(
                    "Formatted {} file(s), {} changed, {} skipped (left unchanged: files that do not parse)",
                    files - skipped,
                    changed,
                    skipped
                );
            } else {
                println!("Formatted {files} file(s), {changed} changed");
            }
        }
        Command::Doc => {
            let manifest = Manifest::load(&cwd)?;
            let path = forge_build::doc(&cwd, &manifest)?;
            let shown = path.strip_prefix(&cwd).unwrap_or(&path);
            println!("Generated docs at {}", shown.display());
        }
        Command::Clean => {
            let target: PathBuf = cwd.join("target");
            if target.exists() {
                std::fs::remove_dir_all(&target)?;
                println!("Removed {}", target.display());
            } else {
                println!("Nothing to clean");
            }
        }
        Command::Add { package } => {
            let req = forge_package::add(&cwd, &package)?;
            print_ok(&format!("Added `{package}` ({req})"));
        }
        Command::Remove { package } => {
            forge_package::remove(&cwd, &package)?;
            print_ok(&format!("Removed `{package}`"));
        }
        Command::Publish => {
            let published = forge_package::publish(&cwd)?;
            print_ok(&format!("Published {published}"));
        }
        Command::Delete { package } => {
            let message = forge_package::delete(&package)?;
            print_ok(&message);
        }
        Command::Install => {
            let start = Instant::now();
            let n = forge_package::install(&cwd)?;
            print_ok(&format!(
                "Installed {n} package(s) in {:.2}s",
                start.elapsed().as_secs_f64()
            ));
        }
        Command::Update => {
            let start = Instant::now();
            let n = forge_package::update(&cwd)?;
            print_ok(&format!(
                "Updated {n} package(s) in {:.2}s",
                start.elapsed().as_secs_f64()
            ));
        }
        Command::Search { query } => {
            let results = forge_package::search(&query)?;
            if results.is_empty() {
                println!("No packages found matching `{query}`");
            }
            for pkg in results {
                let latest = pkg.latest().map(|v| v.version.as_str()).unwrap_or("-");
                println!("{} {} - {}", pkg.name, latest, pkg.description);
            }
        }
        Command::Info { package } => {
            let pkg = forge_package::info(&package)?;
            println!("{} - {}", pkg.name, pkg.description);
            for v in &pkg.versions {
                if v.dependencies.is_empty() {
                    println!("  {} ({})", v.version, v.checksum);
                } else {
                    let deps: Vec<String> = v
                        .dependencies
                        .iter()
                        .map(|(n, r)| format!("{n} {r}"))
                        .collect();
                    println!("  {} ({}) deps: {}", v.version, v.checksum, deps.join(", "));
                }
            }
        }
        Command::Tree => {
            print!("{}", forge_package::tree(&cwd)?);
        }
        Command::Registry { command } => match command {
            RegistryCommand::Sync { url } => {
                if forge_package::is_http_registry(&url) {
                    forge_package::set_registry(&url)?;
                    println!("Registry set to {}", url.trim());
                } else {
                    let (path, backup) = forge_package::sync_registry(&url)?;
                    println!("Synced registry to {}", path.display());
                    if let Some(backup) = backup {
                        println!("Previous local registry backed up to {}", backup.display());
                    }
                }
            }
        },
        Command::Cache { command } => match command {
            CacheCommand::Path => println!("{}", forge_cache::cache_dir()?.display()),
            CacheCommand::Clean => {
                if forge_cache::clean()? {
                    println!("Cleaned package cache");
                } else {
                    println!("Package cache is already empty");
                }
            }
        },
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if use_color() {
                eprintln!("\x1b[1;31merror\x1b[0m: {e}");
            } else {
                eprintln!("error: {e}");
            }
            ExitCode::FAILURE
        }
    }
}
