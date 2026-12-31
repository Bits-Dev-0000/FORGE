# Forge CLI Reference

`forge` is the single entry point for the Ember toolchain. Commands run against the current directory unless noted.

## Version

| Command | Notes |
|---|---|
| `forge --version` | Prints `forge <version>`. |

## Project management

| Command | Notes |
|---|---|
| `forge new <name>` | Creates `<name>/Forge.toml`, `<name>/src/main.emb` (starter program that prints `Hello from <name>!`) and `<name>/.gitignore` (`/target/`). Runs `git init` when the directory is not already a git repository. Fails if the directory exists or the name is invalid. |
| `forge init` | Same layout in the current directory, using the current directory name as the package name. Writes `.gitignore` if it is missing and runs `git init` if needed. Fails if `Forge.toml` exists. |

Package names must start with a lowercase ASCII letter and contain only lowercase letters, digits, `-`, and `_`.

## Development

| Command | Notes |
|---|---|
| `forge check` | Loads and validates `Forge.toml`, verifies the `build.entry` file exists, and runs `emberc check` on it. |
| `forge clean` | Removes `target/` in the current directory if present. |
| `forge build` | Compiles the `build.entry` file with the real Ember compiler (`emberc build <entry> -o <exe>`) and writes `target/<optimization>/<name>` (`.exe` on Windows). Prints `Built` when compiled and `Fresh` when cached. |
| `forge run` | Builds with `emberc`, then runs the produced executable with the project directory as its working directory. Exits non-zero if the program exits non-zero. |
| `forge test` | Runs every `fn test_*()` in `tests/**/*.emb` using Forge's built-in subset evaluator; prints per-test results and a summary. Exits non-zero if any test fails or prints `no tests found` when there are none. |
| `forge fmt` | Parses and rewrites every `.emb` file in the project (skipping `target/`, `.git/`, and dot-directories) in canonical subset format. Files with syntax outside the built-in subset (`struct`, `enum`, `match`, generics, arrays, imports, type annotations) are left unchanged with a warning, and the command still succeeds. |
| `forge doc` | Generates `target/doc/index.md` from `///` doc comments attached to functions in the project sources. |

### Build cache and `target/` layout

`forge build` is incremental. It hashes all `.emb` sources, `Forge.toml` build settings, and the `emberc` binary (path, size, mtime). When the hash is unchanged and the outputs exist, `emberc` is not run and the build prints `Fresh`. Any source or compiler change rebuilds and removes stale cache entries.

`forge build` writes:

```
target/
├── CACHEDIR.TAG                      # cache directory marker
├── .fingerprint/
│   └── <name>-<hash>.json            # inputs, compiler, artifact size, sources
├── deps/
│   └── <name>-<hash>.exe             # copy of the built artifact
└── <optimization>/
    └── <name>.exe                    # the runnable binary
```

`forge doc` adds `target/doc/index.md`. `forge clean` removes all of `target/`.

### Ember compiler discovery

`forge check`, `forge build`, and `forge run` invoke `emberc`, found in this order:

1. The `EMBERC` environment variable (path to `emberc`/`emberc.exe`).
2. `emberc` on `PATH`.
3. `emberc` next to the `forge` executable.
4. `EMBER/target/release/emberc` or `EMBER/target/debug/emberc` in an ancestor directory of the current directory or of the `forge` executable.

`emberc` inherits Forge's stdout/stderr, so compiler diagnostics appear directly; a missing compiler or non-zero compiler exit is reported as a Forge error.

### Built-in subset

`forge test`, `forge fmt`, and `forge doc` use a small self-contained Ember subset implementation in `forge-build`:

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
| `forge add <package>` | Add a dependency (`<name>` or `<name>@<requirement>`), update `Forge.toml`, and install. Bare names use `^<latest>`. |
| `forge remove <package>` | Remove a dependency from `Forge.toml` and re-resolve. |
| `forge install` | Install from `forge.lock` when it still satisfies `Forge.toml`, otherwise resolve and write it. |
| `forge update` | Re-resolve from scratch within manifest constraints and rewrite `forge.lock`. |
| `forge search <query>` | Search registry names and descriptions. |
| `forge info <package>` | Show package description, versions, checksums, and dependencies. |
| `forge tree` | Print the dependency tree from the lockfile (or a fresh resolution). |
| `forge registry sync <url>` | Set the registry. For a hosted HTTP registry URL (default is `https://forge-registry.vercel.app`), saves it to `<forge_home>/registry-url`. For a git URL or local path, clones/updates into `<forge_home>/registry` and uses that directory. Replaces a non-git local registry only after backing it up. |

## Cache management

| Command | Notes |
|---|---|
| `forge cache path` | Prints `<forge_home>/pkg/cache`. |
| `forge cache clean` | Deletes the package cache directory if it exists. |

The global directory is `~/.forge` (`%USERPROFILE%\.forge` on Windows), or the `FORGE_HOME` environment variable when set.

## Exit codes

- `0` — success.
- `1` — any error. The message is printed to stderr as `error: <message>`.
