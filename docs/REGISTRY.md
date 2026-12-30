# Package Registry

> Status: **Local directory registry with git sync implemented.** There is no built-in HTTP client; `forge registry sync <url>` uses system `git`.

Forge reads package metadata and payloads from a registry directory under the Forge home:

```text
<forge_home>/registry/
├── index/<name>.toml
└── packages/<name>-<version>.emb
```

The directory is seeded automatically the first time a registry operation runs and `registry/index/` does not exist.

## Index format

```toml
name = "http"
description = "HTTP client and server utilities"

[[versions]]
version = "0.3.0"
checksum = "sha256:<hex>"
dependencies = { serde = "^1.0" }
```

`dependencies` may be omitted for packages with no dependencies. `forge search` lists all valid index files and filters by name/description; `forge info` prints one index.

## Payloads

Each version has a payload file `packages/<name>-<version>.emb`. The checksum in the index is `sha256:<hex>` of the raw file bytes and is verified before the bytes are stored in the cache. Payloads are placeholder comment text; Forge does not compile or link them.

## Seeded catalog

On first use Forge writes these packages:

| Package | Versions | Dependencies |
|---|---|---|
| `serde` | `1.0.0`, `1.0.219` | — |
| `http` | `0.2.0`, `0.3.0` | `0.3.0` depends on `serde ^1.0` |
| `json` | `1.0.0` | `serde ^1.0` |
| `math` | `0.1.0`, `0.2.0` | — |
| `text` | `1.0.0` | — |

## Syncing from an online (git-hosted) registry

Host the registry as a git repository (for example on GitHub) whose root contains `index/` and `packages/`:

```text
my-ember-registry/
├── index/<name>.toml
└── packages/<name>-<version>.emb
```

Then point Forge at it:

```console
$ forge registry sync https://github.com/<you>/<repo>.git
$ forge search http
$ forge add serde
```

Behavior:

- If `<forge_home>/registry/.git` exists, Forge sets `origin` to the URL and runs `git pull --ff-only`.
- Otherwise Forge clones shallow (`git clone --depth 1`) into a temporary directory, checks that `index/` and `packages/` exist, and moves it into place.
- If a non-git local registry already exists, it is kept as `<forge_home>/registry.backup-<pid>` and the backup path is printed. Nothing is deleted.
- `forge search`, `add`, `install`, `update`, `info`, and `tree` all read the synced registry directory.

Publishing to a shared registry means committing updated `index/*.toml` and `packages/*.emb` files (with matching `sha256:` checksums) and pushing. Publishing commands, authentication, and deduplication are not implemented.

## Integrity

Payload reads are hashed with SHA-256 and compared with the expected checksum from the index or `forge.lock`; mismatches abort installation. Verified bytes are stored in the content-addressed cache at `<forge_home>/pkg/cache/<hex>`.
