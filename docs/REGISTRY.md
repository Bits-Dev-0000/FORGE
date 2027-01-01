# Package Registry

Forge pulls packages from the hosted Forge Registry over HTTP by default:

```text
https://forge-registry.vercel.app
```

The registry URL is chosen in this order:

1. `FORGE_REGISTRY` environment variable.
2. `<forge_home>/registry-url` (written by `forge registry sync <url>`).
3. The default above.

## Commands

```console
$ forge search http
$ forge info http
$ forge add http
$ forge install
$ forge update
```

| Command | HTTP request |
|---|---|
| `forge search <q>` | `GET /api/v1/packages?q=<q>&limit=50` |
| `forge info <name>` | `GET /api/v1/packages/<name>` |
| `forge add <name>` / `install` / `update` | `GET /api/v1/packages/<name>` to resolve, then `GET /api/v1/packages/<name>/<version>/download` for each package |
| `forge tree` | Index requests for the resolved packages |

The HTTP client uses system `curl`, the same way the git registry uses system `git`.

## Hosted API

- `GET /api/v1/packages?q=&page=&limit=` lists packages. `limit` is 1–50.
- `GET /api/v1/packages/<name>` returns `{ "package": { "name", "description", "versions": [...] } }`. Each version has `version`, `checksum`, `dependencies`, and `yanked`.
- `GET /api/v1/packages/<name>/<version>/download` returns the `.tar.gz` archive bytes and an `X-Checksum-Sha256` header.

Yanked versions are ignored during resolution.

## Integrity

The `checksum` from the registry is `sha256:<hex>` of the downloaded archive bytes. Forge hashes the bytes before storing them and aborts on a mismatch. Verified bytes are stored in the content-addressed cache at `<forge_home>/pkg/cache/<hex>`.

## Changing the registry

Set another hosted registry:

```console
$ forge registry sync https://my-registry.example.com
```

For the current session only: `FORGE_REGISTRY=https://... forge search http`.

## Local git registry (legacy)

You can still point Forge at a git-hosted registry whose root contains `index/` and `packages/`:

```console
$ forge registry sync https://github.com/<you>/<repo>.git
```

Forge clones (`git clone --depth 1`) or fast-forward pulls into `<forge_home>/registry` and sets the registry to the local directory. An existing non-git local registry is kept as `<forge_home>/registry.backup-<pid>`.

The legacy directory layout:

```text
<forge_home>/registry/
├── index/<name>.toml
└── packages/<name>-<version>.emb
```

```toml
name = "http"
description = "HTTP client and server utilities"

[[versions]]
version = "0.3.0"
checksum = "sha256:<hex>"
dependencies = { serde = "^1.0" }
```

When no registry is configured, Forge uses the hosted registry, not the seeded catalog. The seeded catalog is only used by tests (`Registry::open_at`).

## Publishing

Set `FORGE_TOKEN` to an API token from the registry dashboard, then run `forge publish` in the project root. Forge packs the project (without `.git`, `target`, and `.forge`) and uploads it to `POST /api/v1/packages`.

Bump `package.version` in `Forge.toml` before you publish an update. A published version cannot be changed.

To remove one version or a whole package that you own:

```console
$ forge delete rand@0.1.0
$ forge delete rand
```

The registry API also accepts `DELETE /api/v1/packages/<name>/<version>` and `DELETE /api/v1/packages/<name>` with the same token.
