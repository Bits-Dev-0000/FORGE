# Architecture

Forge is a Rust workspace of small crates with a thin CLI binary on top. Each crate owns one concern so that later subsystems (compiler integration, resolver, registry) can be added without reshaping what exists.

## Current crates

```text
forge/
├── crates/
│   ├── forge-cli/       # `forge` binary, argument parsing, command dispatch
│   ├── forge-core/      # shared Error/Result type, forge_home()
│   ├── forge-config/    # forge.toml parsing, defaults, validation
│   ├── forge-project/   # project creation and initialization
│   └── forge-cache/     # package cache path and cleanup
└── docs/
```

| Crate | Responsibility | Depends on |
|---|---|---|
| `forge-core` | `Error`, `Result<T>`, global directory resolution (`FORGE_HOME` or `~/.forge`). | — |
| `forge-config` | `Manifest`, `Package`, `Build` structs; TOML loading; name and version validation. | `forge-core` |
| `forge-project` | `create(parent, name)` and `init(dir, name)`; renders the manifest and `src/main.emb`. | `forge-core`, `forge-config` |
| `forge-cache` | Cache directory (`<forge_home>/pkg/cache`) and `clean()`. | `forge-core` |
| `forge-cli` | Defines the CLI surface with clap and maps commands to crate functions. | all of the above |

Dependency direction is one-way: crates never depend on `forge-cli`.

## Planned crates

| Crate | Responsibility |
|---|---|
| `forge-build` | Compiler driver, build graph, incremental compilation, test runner, artifacts. |
| `forge-package` | Package operations behind `add`, `remove`, `install`, `update`, `tree`. |
| `forge-resolver` | PubGrub-inspired dependency resolution over version requirements. |
| `forge-registry` | HTTP registry client: search, metadata, download, checksum verification. |

## Data flow

```text
user
  │
  ▼
forge-cli
  ├── forge-project ──► writes forge.toml, src/main.emb
  ├── forge-config  ──► reads + validates forge.toml
  ├── forge-cache   ──► resolves + cleans the global package cache
  └── (planned)
        ├── forge-package ──► forge-resolver
        │                  ──► forge-registry ──► forge-cache
        └── forge-build ──► Ember compiler API
```

## Error handling

Crates return `forge_core::Result<T>`. Errors are plain messages; the CLI prints them as `error: <message>` to stderr and exits with code `1`. There is no panic-based error path in normal operation.

## Global directory

```text
.forge/
├── config.toml       # planned
├── credentials/      # planned
├── registry/index/   # planned
├── pkg/cache/        # package cache (created by cache/install commands)
├── downloads/        # planned
└── logs/             # planned
```

The location is `<home>/.forge` (`HOME` or `USERPROFILE`), overridable with the `FORGE_HOME` environment variable.

## Relationship with Ember

Forge does not implement the Ember language. Type checking, code generation, and runtime live in the Ember repository. Forge will integrate through a versioned compiler interface and stay compatible with supported Ember releases.

## Build constraints

The CLI is compiled without clap's `color` feature, so the workspace has no `windows-sys` dependency and builds on `x86_64-pc-windows-gnu` without MinGW's `dlltool.exe`.
