use clap::{Parser, Subcommand};
use forge_config::Manifest;
use forge_core::{Error, Result};
use std::path::PathBuf;
use std::process::ExitCode;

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
}

#[derive(Subcommand)]
enum CacheCommand {
    /// Print the package cache directory
    Path,
    /// Delete the package cache
    Clean,
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;

    match cli.command {
        Command::New { name } => {
            let dir = forge_project::create(&cwd, &name)?;
            println!("Created Ember project `{name}` at {}", dir.display());
            println!("  cd {name}");
            println!("  forge check");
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
            let entry = cwd.join(&manifest.build.entry);
            if !entry.is_file() {
                return Err(Error(format!("entry file `{}` not found", manifest.build.entry)));
            }
            println!(
                "Checked {} {}: ok ({} dependencies)",
                manifest.package.name,
                manifest.package.version,
                manifest.dependencies.len()
            );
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
        Command::Build => return not_yet("build"),
        Command::Run => return not_yet("run"),
        Command::Test => return not_yet("test"),
        Command::Fmt => return not_yet("fmt"),
        Command::Doc => return not_yet("doc"),
        Command::Add { .. } => return not_yet("add"),
        Command::Remove { .. } => return not_yet("remove"),
        Command::Install => return not_yet("install"),
        Command::Update => return not_yet("update"),
        Command::Search { .. } => return not_yet("search"),
        Command::Info { .. } => return not_yet("info"),
        Command::Tree => return not_yet("tree"),
    }
    Ok(())
}

fn not_yet(cmd: &str) -> Result<()> {
    Err(Error(format!("`forge {cmd}` is not implemented yet")))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
