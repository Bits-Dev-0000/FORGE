# Architecture

Forge is a Rust workspace of small crates with a thin CLI binary on top. Each crate owns one concern.

## Crates

```text
forge/
├── crates/
│   ├── forge-cli/       # `forge` binary, argument parsing, command dispatch
│   ├── forge-core/      # shared Error/Result, forge_home(), sha256_hex()
│   ├── forge-config/    # Forge.toml and forge.lock parsing, validation, saving
│   ├── forge-project/   # project creation and initialization
│   ├── forge-cache/     # content-addressed package cache
│   ├── forge-build/     # emberc driver: check, build, run, fmt, test, doc; cache and target layout
│   └── forge-package/   # registry, resolver, lockfile handling, package commands
└── docs/
```

| Crate | Responsibility | Depends on |
|---|---|---|
| `forge-core` | `Error`, `Result<T>`, global directory resolution (`FORGE_HOME` or `~/.forge`), `sha256_hex`. | `sha2` |
| `forge-config` | `Manifest`, `Package`, `Build`, `Lockfile`, `LockedPackage`; TOML load/validate/save. | `forge-core`, `serde`, `toml` |
| `forge-project` | `create(parent, name)` and `init(dir, name)`; renders `Forge.toml` and the starter `src/main.emb`. | `forge-core`, `forge-config` |
| `forge-cache` | Cache directory (`<forge_home>/pkg/cache`), `store()`, and `clean()`. | `forge-core` |
| `forge-build` | Real compiler driver: `find_emberc`, `check`, `build`, `run`, `fmt`, `test`, `doc` (all invoke `emberc`). There is no built-in Ember lexer, parser, or evaluator. | `forge-core`, `forge-config` |
| `forge-package` | Local registry directory, `sync_registry` (git clone/pull), version requirements, backtracking resolver, install/update/add/remove/search/info/tree. | `forge-core`, `forge-config`, `forge-cache`, `serde`, `toml` |
| `forge-cli` | Defines the CLI surface with clap and maps commands to crate functions. | all of the above |

Dependency direction is one-way: crates never depend on `forge-cli`.

## Data flow

```text
user
  │
  ▼
forge-cli
  ├── forge-project ──► writes Forge.toml, src/main.emb (greeting program)
  ├── forge-config  ──► reads/validates/saves Forge.toml and forge.lock
  ├── forge-build   ──► emberc (check/build/run/fmt/test/doc); writes target/
  ├── forge-package ──► registry + resolver ──► forge-cache (<forge_home>/pkg/cache)
  └── forge-cache   ──► cache path / clean
```

## Error handling

Crates return `forge_core::Result<T>`. Errors are plain messages; the CLI prints them as `error: <message>` to stderr and exits with code `1`. There is no panic-based error path in normal operation.

## Global directory

```text
.forge/
├── registry/
│   ├── index/        # <name>.toml metadata (seeded on first registry use)
│   └── packages/     # <name>-<version>.emb payload files
└── pkg/
    └── cache/        # content-addressed package payloads (<sha256-hex>)
```

The location is `<home>/.forge` (`HOME` or `USERPROFILE`), overridable with the `FORGE_HOME` environment variable. `config.toml`, `credentials/`, `downloads/`, and `logs/` remain planned.

## Relationship with Ember

Forge is a separate repository from Ember. `forge check`, `forge build`, `forge run`, `forge fmt`, `forge test`, and `forge doc` locate and invoke the real `emberc` from the Ember repository (see `docs/CLI.md` for discovery order). Every command that reads Ember source uses the real Ember lexer, parser, and formatter; `check`, `build`, `run`, and `test` also use the real type checker, ownership checker, and code generator.

## Build constraints

The CLI is compiled without clap's `color` feature, so the workspace has no `windows-sys` dependency and builds on `x86_64-pc-windows-gnu` without MinGW's `dlltool.exe`.
