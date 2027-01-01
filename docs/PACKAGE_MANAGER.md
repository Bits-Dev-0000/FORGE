# Package Manager

`forge add`, `remove`, `install`, `update`, `search`, `info`, and `tree` are implemented in `forge-package`. Packages come from the hosted registry at `https://forge-registry.vercel.app` over HTTP (using system `curl`). Set `FORGE_REGISTRY` or run `forge registry sync <url>` to use a different registry; git-hosted registry directories are still supported (see [REGISTRY.md](REGISTRY.md)).

## Workflow

1. **Read the manifest** — collect dependency requirements from `[dependencies]` in `Forge.toml`.
2. **Resolve** — backtracking search picks the highest version satisfying every requirement (direct and transitive), with one version per package name. Conflicts are reported with the requirement and who asked for it.
3. **Check the lockfile** — `forge install` reuses `forge.lock` when every locked package still exists with the same checksum, satisfies the manifest, and satisfies its own dependency constraints. Otherwise it resolves again.
4. **Fetch** — download the package archive (`GET /api/v1/packages/<name>/<version>/download`) or read the legacy local payload file.
5. **Verify** — hash the downloaded bytes and compare with the registry checksum; mismatches abort.
6. **Store and unpack** — write verified bytes to the content-addressed cache (`<forge_home>/pkg/cache/<hex>`), then unpack the archive into `.forge/deps/<name>/` so `emberc` can import its modules. A progress bar shows on the terminal.
7. **Write the lockfile** — record name, version, source, and checksum in `forge.lock`.

## Command behavior

| Command | Behavior |
|---|---|
| `forge add <package>` | `<package>` is `<name>` or `<name>@<requirement>`. Bare names use `^<latest>`. Adds/updates the entry in `Forge.toml`, then resolves and installs. |
| `forge remove <package>` | Removes the entry from `[dependencies]`, then re-resolves and installs. Fails if the package is not a direct dependency. |
| `forge install` | Installs exactly what `forge.lock` specifies when it is still valid; resolves first if the lockfile is missing or stale. |
| `forge update` | Ignores the lockfile, resolves the newest versions allowed by `Forge.toml`, and rewrites `forge.lock`. |
| `forge search <query>` | Case-insensitive substring match on package name or description. |
| `forge info <package>` | Prints description and all versions with checksums and dependencies. |
| `forge tree` | Prints the resolved dependency tree using the lockfile when valid, otherwise a fresh resolution. Shared/cyclic nodes are marked `(*)`. |

## Dependency sources

All dependencies are registry requirements:

```toml
[dependencies]
serde = "^1.0"
```

`source` in `forge.lock` is `registry`, meaning the configured registry (hosted HTTP registry by default, or a local/git registry directory). Per-package git and path sources are not supported.

## Version requirements

A requirement is a comma-separated list of constraints, all of which must match:

| Form | Meaning |
|---|---|
| `*` | Any version. |
| `^1.2.3` | `>=1.2.3, <2.0.0`; for `0.y.z` the upper bound is `0.(y+1).0`; for `0.0.z` it is `0.0.(z+1)`. |
| `~1.2.3` | `>=1.2.3, <1.3.0`. |
| `=1.2.3` | Exactly that version (partials fill missing parts with zero). |
| `>=`, `<=`, `>`, `<` | Direct comparison against the given (possibly partial) version. |
| `1`, `1.2` | Bare partial version: `1` means `>=1.0.0, <2.0.0`; `1.2` means `>=1.2.0, <1.3.0`. |
| `1.2.3` | Bare full version: exactly that version. |

## Cache

Downloaded package archives are cached under `<forge_home>/pkg/cache/` keyed by the SHA-256 hex digest (without the `sha256:` prefix). `forge cache clean` removes the cache; it is always safe because packages can be downloaded from the registry again.

## Limitations

- Resolution is a simple backtracking search, not PubGrub; error messages list the conflicting requirements but do not produce a full derivation graph.
- Only one version per package name is selected.
- Package archives (`.tar.gz`) are unpacked into `.forge/deps/<name>/` and loaded by `emberc` through `EMBER_DEPS`, which Forge sets for build, run, check, test, and doc. Packages are not compiled as separate libraries.
