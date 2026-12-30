# Manifest — `forge.toml`

Every Forge project has a `forge.toml` at its root. It defines package metadata, dependencies, and build settings.

The format is proposed and may change as the toolchain evolves.

## Example

```toml
[package]
name = "hello-ember"
version = "0.1.0"
edition = "2026"
description = "My first Ember application"

[dependencies]
serde = "^1.0"

[build]
entry = "src/main.emb"
target = "native"
optimization = "development"
```

## `[package]` (required)

| Key | Type | Required | Rules |
|---|---|---|---|
| `name` | string | yes | Starts with a lowercase ASCII letter; only lowercase letters, digits, `-`, `_`. |
| `version` | string | yes | `MAJOR.MINOR.PATCH`, optionally followed by `-prerelease` or `+build`. |
| `edition` | string | yes | Non-empty. Example: `"2026"`. |
| `description` | string | no | Free text. |

## `[dependencies]` (optional)

A table mapping package name to a version requirement string.

```toml
[dependencies]
serde = "^1.0"
```

Version requirements are strings interpreted by the resolver: `*`, `^`, `~`, `=`, `>=`, `<=`, `>`, `<`, bare partial/full versions, and comma-separated lists (see [PACKAGE_MANAGER.md](PACKAGE_MANAGER.md)). `forge add` rewrites the manifest, preserving fields and defaults for `[build]`.

## `[build]` (optional)

| Key | Default | Description |
|---|---|---|
| `entry` | `src/main.emb` | Entry source file, relative to the project root. |
| `target` | `native` | Compilation target. |
| `optimization` | `development` | Optimization profile. |

Missing keys in `[build]` fall back to the defaults above.

## Validation

`forge check` and project-level commands load the manifest and reject:

- Invalid TOML syntax.
- Missing required fields or sections.
- Invalid `package.name` or `package.version`.
- An empty `package.edition`.
- A missing `build.entry` file, or an entry that fails to parse (checked by `forge check`, `build`, `run`, `doc`).

## Generated manifest

`forge new` and `forge init` create:

```toml
[package]
name = "<name>"
version = "0.1.0"
edition = "2026"
description = "My Ember application"

[build]
entry = "src/main.emb"
target = "native"
optimization = "development"
```

and `src/main.emb` containing a greeting program:

```ember
fn main() {
    print("Hello from <name>!");
}
```
