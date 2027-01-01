# ⚒️ Forge — The Official Ember Toolchain

**One toolchain. One command.**

Forge is the unified command-line interface, compiler toolchain manager, build system, and package manager for the Ember programming language.

Forge provides a complete development workflow for creating, building, running, testing, formatting, and managing Ember projects.

> Forge is the official developer toolchain for Ember.

## Vision

Forge aims to provide a fast, reliable, and integrated development experience.

Instead of requiring developers to manage separate tools for project creation, compilation, dependencies, and builds, Forge brings these capabilities together in one executable.

## Core Features

- **Unified CLI:** One command for the complete development workflow.
- **Project Management:** Create and initialize Ember projects.
- **Build System:** Build and run projects with the real `emberc` compiler.
- **Package Manager:** Add, remove, install, and update dependencies.
- **Dependency Resolver:** PubGrub-inspired dependency resolution.
- **Lockfile:** Reproducible dependency installation.
- **Global Cache:** Content-addressed package storage.
- **Registry Integration:** Search, download, and distribute packages.
- **Testing:** Run project tests.
- **Formatting:** Format Ember source files.
- **Documentation:** Generate project documentation.

## Installation

Build from source:

```bash
cargo build --release
# binary at target/release/forge (target/release/forge.exe on Windows)
```

Documentation for each subsystem lives in [`docs/`](docs/).

## Quick Start

Create a new Ember project (its `src/main.emb` greets you with `Hello from hello-ember!`):

```bash
forge new hello-ember
cd hello-ember
```

Build:

```bash
forge build
```

Run:

```bash
forge run
```

Test:

```bash
forge test
```

## CLI Commands

### Project Management

```bash
forge new hello-ember
forge init
```

### Development

```bash
forge check
forge build
forge run
forge test
forge fmt
forge doc
forge clean
```

### Package Management

```bash
forge add serde
forge remove serde
forge install
forge update
forge search http
forge info serde
forge tree
```

### Cache Management

```bash
forge cache path
forge cache clean
```

### Version

```bash
forge --version
```

## Project Structure

A typical Forge-managed project:

```text
hello-ember/
│
├── Forge.toml
├── forge.lock
│
└── src/
    ├── main.emb
    ├── math.emb
    └── utils.emb
```

## Project Manifest — Forge.toml

Example configuration:

```toml
[package]
name = "hello-ember"
version = "0.1.0"
edition = "2026"
description = "My first Ember application"

[dependencies]
serde = "^1.0"

[build]
entry = "src/main.emb"
target = "native"
optimization = "development"
```

The manifest format is proposed and will evolve during implementation.

## Lockfile — forge.lock

Forge maintains a lockfile containing:

- Exact resolved package versions.
- Dependency sources.
- Package checksums.
- Dependency graph information.
- Reproducible installation metadata.

Example:

```toml
lock_version = 1

[[package]]
name = "serde"
version = "1.0.219"
source = "registry"
checksum = "sha256:..."
```

## Forge Global Directory

Default location:

Linux / macOS:

```text
~/.forge/
```

Windows:

```text
%USERPROFILE%\.forge\
```

Proposed structure:

```text
.forge/
│
├── config.toml
├── credentials/
│
├── registry/
│   └── index/
│
├── pkg/
│   └── cache/
│
├── downloads/
│
└── logs/
```

## Architecture

Forge is implemented in Rust and organized into modular internal crates.

```text
Forge
│
├── CLI
│
├── Project Manager
│   ├── Project Creation
│   ├── Manifest Management
│   └── Configuration
│
├── Compiler Integration
│   ├── Ember Compiler API
│   ├── Compilation Requests
│   └── Diagnostics
│
├── Package Manager
│   ├── Dependency Resolver
│   ├── Registry Client
│   ├── Downloader
│   ├── Checksum Verification
│   └── Package Cache
│
└── Build System
    ├── Build Graph
    ├── Incremental Compilation
    ├── Test Runner
    └── Artifact Management
```

## Repository Structure

```text
forge/
│
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── .gitignore
│
├── crates/
│   ├── forge-cli/
│   ├── forge-core/
│   ├── forge-config/
│   ├── forge-project/
│   ├── forge-package/
│   ├── forge-build/
│   └── forge-cache/
│
├── examples/
│
├── tests/
│
└── docs/
    ├── CLI.md
    ├── PACKAGE_MANAGER.md
    ├── MANIFEST.md
    ├── LOCKFILE.md
    ├── REGISTRY.md
    └── ARCHITECTURE.md
```

## Technology Stack

| Component | Technology |
|---|---|
| Implementation language | Rust |
| CLI | Rust |
| Configuration | TOML |
| Package registry | HTTP-based registry |
| Dependency resolution | PubGrub-inspired |
| Integrity verification | SHA-256 |
| Package cache | Content-addressed storage |
| Compiler integration | Ember compiler API |
| Build system | Custom Rust implementation |

## Development Roadmap

| Phase | Milestone |
|---|---|
| 1 | Rust workspace and CLI |
| 2 | Project creation and initialization |
| 3 | Manifest parsing and validation |
| 4 | Ember compiler integration |
| 5 | Build and run commands |
| 6 | Package management |
| 7 | Dependency resolution |
| 8 | Registry and downloads |
| 9 | Lockfile and global cache |
| 10 | Testing, documentation, and releases |

## VS Code icon

`assets/forge.svg` is the custom file icon for `Forge.toml` in the
`vscode-icons` theme. Copy it to
`%APPDATA%\Code\User\vsicons-custom-icons\file_type_forge.svg` and add the
association to `vsicons.associations.files` in `settings.json`:

```json
{ "icon": "forge", "extensions": ["Forge.toml"], "format": "svg", "filename": true }
```

Run **Icons: Apply Icons Customization** from the command palette, then reload
the window.

## Relationship with Ember

Forge and Ember are separate projects with clearly defined responsibilities.

**Ember repository:**
The language specification, compiler, type checker, ownership system, code generation, and runtime.

**Forge repository:**
The CLI, project management, compiler integration, package manager, dependency resolution, registry, and build orchestration.

`forge check`, `forge build`, `forge run`, `forge fmt`, `forge test`, and `forge doc` invoke the real Ember compiler (`emberc`). Forge finds it from `EMBERC`, then `PATH`, then next to `forge`, then `EMBER/target/{release,debug}` in ancestor directories. Compiler diagnostics are passed through unchanged.

Repository: [Ember](https://github.com/Bits-Dev-0000/EMBER)

## Project Status

All CLI commands are implemented. `forge check`, `build`, `run`, `fmt`, `test`, and `doc` all use the real `emberc` compiler; the old built-in Ember subset parser and evaluator are removed. Packages come from the hosted HTTP registry at `https://forge-registry.vercel.app` (fetched with system `curl`), or from a git-hosted/local registry directory that can be synced with `forge registry sync <url>`. See [`docs/`](docs/) for exact behavior and limitations.

## Contributing

Contributions, ideas, bug reports, and feature requests are welcome.

Please open an issue before implementing significant architectural changes.

## License

Apache License, Version 2.0

---

**Forge — One toolchain. One command.**
