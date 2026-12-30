# Package Manager

> Status: **Planned.** Only `forge cache path` and `forge cache clean` exist today. `add`, `remove`, `install`, `update`, `search`, `info`, and `tree` are placeholders.

The package manager resolves dependencies, downloads packages from the registry, verifies them, and stores them in the global cache.

## Planned workflow

1. **Read the manifest** — collect dependency requirements from `[dependencies]` in `forge.toml`.
2. **Resolve** — compute a set of exact versions that satisfies every requirement. Resolution is PubGrub-inspired: it works on version ranges and reports conflicts with an explanation.
3. **Check the lockfile** — if `forge.lock` already satisfies the manifest, reuse its exact versions instead of resolving again.
4. **Fetch** — for each package not already in the cache, download it through the registry client.
5. **Verify** — check the archive's SHA-256 against the expected checksum. Mismatches are rejected.
6. **Store** — place the verified package in the content-addressed cache.
7. **Write the lockfile** — record the resolved versions, sources, and checksums in `forge.lock`.

## Command behavior

| Command | Behavior |
|---|---|
| `forge add <package>` | Add the latest compatible version to `[dependencies]`, resolve, install, and update `forge.lock`. |
| `forge remove <package>` | Remove the entry from `[dependencies]`, then re-resolve and update `forge.lock`. |
| `forge install` | Install exactly what `forge.lock` specifies; resolve first if the lockfile is missing or stale. |
| `forge update` | Ignore the lockfile, resolve the newest versions allowed by `forge.toml`, and rewrite `forge.lock`. |
| `forge search <query>` | Query the registry for matching packages. |
| `forge info <package>` | Show metadata for a package: versions, description, source. |
| `forge tree` | Print the resolved dependency graph as a tree. |

## Dependency sources

The initial design supports registry dependencies:

```toml
[dependencies]
serde = "^1.0"
```

The registry defaults to `https://registry.forge.dev`. Other source kinds (git, local path) are not designed yet.

## Cache

Packages are cached under `<forge_home>/pkg/cache/` in a content-addressed layout, keyed by checksum. `forge cache clean` removes the cache; it is always safe to do so because packages can be re-downloaded.

## Version requirements

The manifest stores requirements as strings such as `^1.0`. The exact grammar (caret, tilde, comparison operators, wildcards) will be specified together with the resolver.
