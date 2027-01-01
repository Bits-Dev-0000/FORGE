# Forge CLI Reference

`forge` is the single entry point for the Ember toolchain. Commands run against the current directory unless noted.

## Version

| Command | Notes |
|---|---|
| `forge --version` | Prints `forge <version>`. |

## Project management

| Command | Notes |
|---|---|
| `forge new <name>` | Creates `<name>/Forge.toml`, `<name>/src/main.emb` (starter program that prints `Hello from <name>!`) and `<name>/.gitignore` (`/target/` and `.forge/`). Runs `git init` when the directory is not already a git repository. Fails if the directory exists or the name is invalid. |
| `forge init` | Same layout in the current directory, using the current directory name as the package name. Writes `.gitignore` if it is missing and runs `git init` if needed. Fails if `Forge.toml` exists. |

Package names must start with a lowercase ASCII letter and contain only lowercase letters, digits, `-`, and `_`.

## Development

| Command | Notes |
|---|---|
| `forge check` | Loads and validates `Forge.toml`, verifies the `build.entry` file exists, and runs `emberc check` on it. |
| `forge clean` | Removes `target/` in the current directory if present. |
| `forge build` | Compiles the `build.entry` file with the real Ember compiler (`emberc build <entry> -o <exe>`) and writes `target/<optimization>/<name>` (`.exe` on Windows). Prints `Built` when compiled and `Fresh` when cached. |
| `forge run` | Builds with `emberc`, then runs the produced executable with the project directory as its working directory. Exits non-zero if the program exits non-zero. |
| `forge test` | Runs every zero-argument `fn test_*()` in `tests/**/*.emb` with `emberc test` (the real Ember parser, type checker, and code generator). Each test file is compiled to a native test harness and run. Test files need no `main`, can use the full language (imports, structs, `for`, `assert(cond[, message])`), and print or fail with panics. Prints `test <file>::<name> ... ok` / `... FAILED: <message>` and a summary. Exits non-zero if any test fails or prints `no tests found` when there are none. |
| `forge fmt` | Parses and rewrites every `.emb` file in the project (skipping `target/`, `.git/`, and dot-directories) with `emberc fmt --write` (the real Ember lexer, parser, and formatter). Supports full Ember syntax and keeps comments. Files that do not parse are left unchanged with a warning, and the command still succeeds. |
| `forge doc` | Generates `target/doc/index.md` from `///` doc comments on top-level functions, using `emberc doc` (the real Ember parser). Signatures include parameter and return types. |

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

`forge check`, `forge build`, `forge run`, `forge fmt`, `forge test`, and `forge doc` invoke `emberc`, found in this order:

1. The `EMBERC` environment variable (path to `emberc`/`emberc.exe`).
2. `emberc` on `PATH`.
3. `emberc` next to the `forge` executable.
4. `EMBER/target/release/emberc` or `EMBER/target/debug/emberc` in an ancestor directory of the current directory or of the `forge` executable.

`emberc` inherits Forge's stdout/stderr, so compiler diagnostics appear directly; a missing compiler or non-zero compiler exit is reported as a Forge error.

### Real compiler for every command

`forge-build` no longer contains its own Ember lexer, parser, or evaluator. Every command that reads Ember source uses the real compiler:

- `forge check`, `forge build`, and `forge run` call `emberc check`, `emberc build`, and the built binary. They need `emberc` and `rustc`.
- `forge fmt` calls `emberc fmt --write` for all files in one call. It needs `emberc` but no `rustc`.
- `forge test` calls `emberc test <files...>` from the project directory. `emberc` parses, type-checks, and ownership-checks each test file with the real compiler, compiles a small harness (`rustc`) whose `main` runs each zero-argument `test_*` function with a panic catcher, and prints one `test <file>::<name> ... ok` or `... FAILED: <message>` line per test. `assert(cond)` or `assert(cond, message)` panics on failure.
- `forge doc` calls `emberc doc <files...>` from the project directory. `emberc` parses each module with the real parser and prints a markdown section per file; `forge` adds the project header and writes `target/doc/index.md`.

## Package management

See [PACKAGE_MANAGER.md](PACKAGE_MANAGER.md).

| Command | Purpose |
|---|---|
| `forge add <package>` | Add a dependency (`<name>` or `<name>@<requirement>`), update `Forge.toml`, and install. Bare names use `^<latest>`. |
| `forge publish` | Pack the current project (without `.git`, `target`, `.forge`) and upload it to the registry. Needs `FORGE_TOKEN`. |
| `forge delete <package>` | Delete a package (`<name>`) or one version (`<name>@<version>`) that you own. Needs `FORGE_TOKEN`. |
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
