# Package Registry

> Status: **Planned.** No registry client or server exists yet.

The registry stores package metadata and release archives and serves them over HTTP.

## Proposed endpoint

```text
https://registry.forge.dev
```

## Concepts

- **Package** — identified by name, containing one or more published versions.
- **Version** — an immutable release with a version number, checksum, and archive URL.
- **Archive** — source tarball for a single version.
- **Index** — metadata for all packages, cached locally under `<forge_home>/registry/index/`.

## Planned client operations

| Operation | Used by |
|---|---|
| Search packages by name or keyword | `forge search` |
| Fetch package metadata and version list | `forge info`, dependency resolution |
| Download a version archive | `forge install`, `forge update` |
| Verify the archive checksum | Package installation |

## Integrity

Every published version has a `sha256` checksum. Downloaded archives are hashed and compared against the checksum before being unpacked. Packages are stored in the content-addressed cache under `<forge_home>/pkg/cache/`.

## Local layout

```text
.forge/
├── registry/
│   └── index/        # cached registry metadata
├── pkg/
│   └── cache/        # content-addressed package archives
└── downloads/        # temporary downloads before verification
```

## Open questions

- Authentication and publishing (`forge publish`, tokens in `credentials/`).
- Registry API request/response schema.
- Mirror and offline configuration in `config.toml`.
