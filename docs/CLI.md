# Forge CLI Reference

`forge` is the single entry point for the Ember toolchain. Commands run against the current directory unless noted.

## Version

| Command | Notes |
|---|---|
| `forge --version` | Prints `forge <version>`. |

## Project management

| Command | Notes |
|---|---|
| `forge new <name>` | Creates `<name>/forge.toml` and `<name>/src/main.emb` with a starter program that prints `Hello from <name>!`. Fails if the directory exists or the name is invalid. |
| `forge init` | Same layout in the current directory, using the current directory name as the package name. Fails if `forge.toml` exists. |

Package names must start with a lowercase ASCII letter and contain only lowercase letters, digits, `-`, and `_`.

## Development

| Command | Notes |
|---|---|
| `forge check` | Loads and validates `forge.toml`, verifies the `build.entry` file exists, and parses it. |
| `forge clean` | Removes `target/` in the current directory if present. |
| `forge build` | Parses the entry file (which must define `fn main()`) and all `src/**/*.emb`, then writes `target/<optimization>/<name>.artifact`. |
| `forge run` | Builds, then executes top-level statements and `main` from the entry file. |
| `forge test` | Runs every `fn test_*()` in `tests/**/*.emb`; prints per-test results and a summary. Exits non-zero if any test fails or prints `no tests found` when there are none. |
| `forge fmt` | Parses and rewrites every `.emb` file in the project (skipping `target/`, `.git/`, and dot-directories) in canonical format: 4-space indentation, one statement per line, double-quoted strings, blank line between top-level items. |
| `forge doc` | Generates `target/doc/index.md` from `///` doc comments attached to functions. |

### Ember subset

Forge currently ships a small self-contained Ember implementation used by `build`, `run`, `test`, `fmt`, and `doc`:

- Top-level `fn name(params) { ... }` and statements; `///` doc comments and `//` comments.
- `let x = expr;`, `x = expr;`, `if`/`else`, `while`, `return`.
- Strings, numbers, booleans; arithmetic, comparison, and logical operators; string concatenation with `+`.
- Builtins: `print`, `assert(cond[, message])`, `len(string)`, `str(value)`.
- Functions are called by name; arguments and return values are dynamically typed.
- Execution is capped at 2,000,000 steps to stop runaway loops.

## Package management

See [PACKAGE_MANAGER.md](PACKAGE_MANAGER.md).

| Command | Purpose |
|---|---|
| `forge add <package>` | Add a dependency (`<name>` or `<name>@<requirement>`), update `forge.toml`, and install. Bare names use `^<latest>`. |
| `forge remove <package>` | Remove a dependency from `forge.toml` and re-resolve. |
| `forge install` | Install from `forge.lock` when it still satisfies `forge.toml`, otherwise resolve and write it. |
| `forge update` | Re-resolve from scratch within manifest constraints and rewrite `forge.lock`. |
| `forge search <query>` | Search registry names and descriptions. |
| `forge info <package>` | Show package description, versions, checksums, and dependencies. |
| `forge tree` | Print the dependency tree from the lockfile (or a fresh resolution). |

## Cache management

| Command | Notes |
|---|---|
| `forge cache path` | Prints `<forge_home>/pkg/cache`. |
| `forge cache clean` | Deletes the package cache directory if it exists. |

The global directory is `~/.forge` (`%USERPROFILE%\.forge` on Windows), or the `FORGE_HOME` environment variable when set.

## Exit codes

- `0` — success.
- `1` — any error. The message is printed to stderr as `error: <message>`.
