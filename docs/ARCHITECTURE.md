# Architecture

Forge is a Rust workspace of small crates with a thin CLI binary on top. Each crate owns one concern.

## Crates

```text
forge/
├── crates/
│   ├── forge-cli/       # `forge` binary, argument parsing, command dispatch
│   ├── forge-core/      # shared Error/Result, forge_home(), sha256_hex()
│   ├── forge-config/    # forge.toml and forge.lock parsing, validation, saving
│   ├── forge-project/   # project creation and initialization
│   ├── forge-cache/     # content-addressed package cache
│   ├── forge-build/     # Ember lexer, parser, evaluator, formatter, docs, test runner
│   └── forge-package/   # registry, resolver, lockfile handling, package commands
└── docs/
```

| Crate | Responsibility | Depends on |
|---|---|---|
| `forge-core` | `Error`, `Result<T>`, global directory resolution (`FORGE_HOME` or `~/.forge`), `sha256_hex`. | `sha2` |
| `forge-config` | `Manifest`, `Package`, `Build`, `Lockfile`, `LockedPackage`; TOML load/validate/save. | `forge-core`, `serde`, `toml` |
| `forge-project` | `create(parent, name)` and `init(dir, name)`; renders `forge.toml` and the starter `src/main.emb`. | `forge-core`, `forge-config` |
| `forge-cache` | Cache directory (`<forge_home>/pkg/cache`), `store()`, and `clean()`. | `forge-core` |
| `forge-build` | Self-contained Ember subset: lexer, parser, tree-walk interpreter, formatter, doc generator; `build`, `run`, `test`, `format_project`, `doc`. | `forge-core`, `forge-config` |
| `forge-package` | Seeded local registry, version requirements, backtracking resolver, install/update/add/remove/search/info/tree. | `forge-core`, `forge-config`, `forge-cache`, `serde`, `toml` |
| `forge-cli` | Defines the CLI surface with clap and maps commands to crate functions. | all of the above |

Dependency direction is one-way: crates never depend on `forge-cli`.

## Data flow

```text
user
  │
  ▼
forge-cli
  ├── forge-project ──► writes forge.toml, src/main.emb (greeting program)
  ├── forge-config  ──► reads/validates/saves forge.toml and forge.lock
  ├── forge-build   ──► lex/parse/eval/fmt/doc; writes target/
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

Forge currently contains a minimal, self-contained Ember language implementation in `forge-build` so every CLI command works end to end without an external compiler. It is not the full Ember language: no type checker, modules, structs, or code generation — `build` produces a metadata artifact and `run` interprets the entry file. Replacing this with the real Ember compiler behind a versioned interface remains future work.

## Build constraints

The CLI is compiled without clap's `color` feature, so the workspace has no `windows-sys` dependency and builds on `x86_64-pc-windows-gnu` without MinGW's `dlltool.exe`.
