# Forge CLI Reference

`forge` is the single entry point for the Ember toolchain. Commands run against the current directory unless noted.

## Status legend

- **Implemented** — works today.
- **Planned** — accepted by the CLI, exits with `not implemented yet`.

## Version

| Command | Status | Notes |
|---|---|---|
| `forge --version` | Implemented | Prints `forge <version>`. |

## Project management

| Command | Status | Notes |
|---|---|---|
| `forge new <name>` | Implemented | Creates `<name>/forge.toml` and `<name>/src/main.emb`. Fails if the directory exists or the name is invalid. |
| `forge init` | Implemented | Same layout in the current directory. Package name is taken from the directory name. Fails if `forge.toml` exists. |

Package names must start with a lowercase ASCII letter and contain only lowercase letters, digits, `-`, and `_`.

## Development

| Command | Status | Notes |
|---|---|---|
| `forge check` | Implemented | Loads and validates `forge.toml`, and verifies the `build.entry` file exists. |
| `forge clean` | Implemented | Removes `target/` in the current directory if present. |
| `forge build` | Planned | Requires Ember compiler integration. |
| `forge run` | Planned | Builds and runs the entry point. |
| `forge test` | Planned | Runs project tests. |
| `forge fmt` | Planned | Formats `.emb` source files. |
| `forge doc` | Planned | Generates project documentation. |

## Package management

All commands in this section are **Planned**. See [PACKAGE_MANAGER.md](PACKAGE_MANAGER.md).

| Command | Purpose |
|---|---|
| `forge add <package>` | Add a dependency and update `forge.toml` / `forge.lock`. |
| `forge remove <package>` | Remove a dependency. |
| `forge install` | Resolve and install dependencies from `forge.toml`. |
| `forge update` | Refresh dependency versions within manifest constraints. |
| `forge search <query>` | Search the registry. |
| `forge info <package>` | Show package metadata. |
| `forge tree` | Print the resolved dependency tree. |

## Cache management

| Command | Status | Notes |
|---|---|---|
| `forge cache path` | Implemented | Prints `<forge_home>/pkg/cache`. |
| `forge cache clean` | Implemented | Deletes the package cache directory if it exists. |

The global directory is `~/.forge` (`%USERPROFILE%\.forge` on Windows), or the `FORGE_HOME` environment variable when set.

## Exit codes

- `0` — success.
- `1` — any error. The message is printed to stderr as `error: <message>`.
