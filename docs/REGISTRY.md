# Package Registry

> Status: **Local file-based registry implemented.** There is no HTTP server or network client yet.

Forge reads package metadata and payloads from a local registry directory under the Forge home:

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

## Integrity

Downloads/payload reads are hashed with SHA-256 and compared with the expected checksum from the index or `forge.lock`; mismatches abort installation. Verified bytes are stored in the content-addressed cache at `<forge_home>/pkg/cache/<hex>`.

## Relationship to the planned HTTP registry

The intended public endpoint remains `https://registry.forge.dev`, with publishing, authentication, mirrors, and archive downloads still unimplemented. The local layout mirrors the planned index structure so an HTTP client can be added behind `Registry` later.
