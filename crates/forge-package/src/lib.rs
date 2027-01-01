use forge_config::{Lockfile, LockedPackage, Manifest};
use forge_core::{forge_home, sha256_hex, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const REGISTRY_SOURCE: &str = "registry";

/// Hosted Forge registry used when `FORGE_REGISTRY` and `<forge_home>/registry-url` are not set.
pub const DEFAULT_REGISTRY_URL: &str = "https://forge-registry.vercel.app";
pub const REGISTRY_URL_FILE: &str = "registry-url";

/// Is `url` a hosted HTTP registry (not a git URL)?
pub fn is_http_registry(url: &str) -> bool {
    let u = url.trim();
    (u.starts_with("http://") || u.starts_with("https://")) && !u.ends_with(".git")
}

/// Registry URL: `FORGE_REGISTRY` env, then `<forge_home>/registry-url`, then [`DEFAULT_REGISTRY_URL`].
pub fn registry_url() -> Result<String> {
    if let Ok(u) = std::env::var("FORGE_REGISTRY") {
        let u = u.trim().to_string();
        if !u.is_empty() {
            return Ok(u);
        }
    }
    let file = forge_home()?.join(REGISTRY_URL_FILE);
    if file.is_file() {
        let u = fs::read_to_string(&file)?.trim().to_string();
        if !u.is_empty() {
            return Ok(u);
        }
    }
    Ok(DEFAULT_REGISTRY_URL.to_string())
}

/// Save the registry URL used by later commands.
pub fn set_registry(url: &str) -> Result<()> {
    let url = url.trim();
    if url.is_empty() {
        return Err(Error("registry URL is empty".into()));
    }
    let home = forge_home()?;
    fs::create_dir_all(&home)?;
    fs::write(home.join(REGISTRY_URL_FILE), format!("{url}\n"))?;
    Ok(())
}

struct HttpResponse {
    status: u16,
    body: Vec<u8>,
}

/// GET a URL with the system `curl` (same approach as using system `git` for git registries).
fn http_get(url: &str) -> Result<HttpResponse> {
    let output = Command::new("curl")
        .args(["-sS", "-L", "--max-time", "60", "-w", "\n%{http_code}", url])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error(format!("cannot run `curl`: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(Error(format!("request to {url} failed: {}", stderr.trim())));
    }
    let stdout = output.stdout;
    let Some(pos) = stdout.iter().rposition(|&b| b == b'\n') else {
        return Err(Error(format!("invalid response from {url}")));
    };
    let status: u16 = std::str::from_utf8(&stdout[pos + 1..])
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .ok_or_else(|| Error(format!("invalid response from {url}")))?;
    Ok(HttpResponse { status, body: stdout[..pos].to_vec() })
}

/// Run `curl` with explicit arguments and split the trailing HTTP status code.
fn curl_request(args: &[String]) -> Result<HttpResponse> {
    let output = Command::new("curl")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error(format!("cannot run `curl`: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(Error(format!("request failed: {}", stderr.trim())));
    }
    let stdout = output.stdout;
    let Some(pos) = stdout.iter().rposition(|&b| b == b'\n') else {
        return Err(Error("invalid registry response".into()));
    };
    let status: u16 = std::str::from_utf8(&stdout[pos + 1..])
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .ok_or_else(|| Error("invalid registry response".into()))?;
    Ok(HttpResponse { status, body: stdout[..pos].to_vec() })
}

fn api_token() -> Result<String> {
    if let Ok(t) = std::env::var("FORGE_TOKEN") {
        let t = t.trim().to_string();
        if !t.is_empty() {
            return Ok(t);
        }
    }
    Err(Error(
        "missing API token; set FORGE_TOKEN to a token from the registry dashboard".into(),
    ))
}

fn api_error(url: &str, resp: &HttpResponse) -> Error {
    let text = String::from_utf8_lossy(&resp.body);
    let text = text.trim();
    let short: String = text.chars().take(300).collect();
    if short.is_empty() {
        Error(format!("registry request {url} failed with HTTP {}", resp.status))
    } else {
        Error(format!("registry request {url} failed with HTTP {}: {short}", resp.status))
    }
}

fn encode_query(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[derive(Deserialize)]
struct ApiDetail {
    package: ApiPackage,
}

#[derive(Deserialize)]
struct ApiPackage {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    versions: Vec<ApiVersion>,
}

#[derive(Deserialize)]
struct ApiVersion {
    version: String,
    #[serde(default)]
    checksum: String,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
    #[serde(default)]
    yanked: bool,
}

#[derive(Deserialize)]
struct ApiList {
    #[serde(default)]
    packages: Vec<ApiListItem>,
    #[serde(default)]
    total: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiListItem {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    latest_version: Option<String>,
}

fn parse_detail(body: &[u8]) -> Result<IndexFile> {
    let detail: ApiDetail =
        serde_json::from_slice(body).map_err(|e| Error(format!("invalid registry response: {e}")))?;
    Ok(IndexFile {
        name: detail.package.name,
        description: detail.package.description,
        versions: detail
            .package
            .versions
            .into_iter()
            .filter(|v| !v.yanked)
            .map(|v| IndexVersion {
                version: v.version,
                checksum: v.checksum,
                dependencies: v.dependencies,
            })
            .collect(),
    })
}

fn git(args: &[&OsStr]) -> Result<()> {
    let output = Command::new("git")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error(format!("cannot run `git`: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(Error(format!("git failed: {}", stderr.trim())));
    }
    Ok(())
}

/// Clone (first time) or fast-forward pull the registry from a git URL into `<forge_home>/registry`.
/// Returns the registry path and, when a non-git local registry was replaced, its backup path.
pub fn sync_registry(url: &str) -> Result<(PathBuf, Option<PathBuf>)> {
    let url = url.trim();
    if url.is_empty() {
        return Err(Error("registry URL is empty".into()));
    }
    let home = forge_home()?;
    fs::create_dir_all(&home)?;
    let registry = home.join("registry");

    if registry.join(".git").is_dir() {
        let reg = registry.as_os_str();
        match Command::new("git")
            .arg("-C")
            .arg(&registry)
            .args(["remote", "get-url", "origin"])
            .stdin(Stdio::null())
            .output()
        {
            Ok(out) if out.status.success() => {
                git(&[OsStr::new("-C"), reg, OsStr::new("remote"), OsStr::new("set-url"), OsStr::new("origin"), OsStr::new(url)])?;
            }
            _ => {
                git(&[OsStr::new("-C"), reg, OsStr::new("remote"), OsStr::new("add"), OsStr::new("origin"), OsStr::new(url)])?;
            }
        }
        git(&[OsStr::new("-C"), reg, OsStr::new("pull"), OsStr::new("--ff-only")])?;
        set_registry(url)?;
        return Ok((registry, None));
    }

    let tmp = home.join(format!("registry.sync-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let clone = git(&[
        OsStr::new("clone"),
        OsStr::new("--depth"),
        OsStr::new("1"),
        OsStr::new(url),
        tmp.as_os_str(),
    ]);
    if let Err(e) = clone {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    if !tmp.join("index").is_dir() || !tmp.join("packages").is_dir() {
        let _ = fs::remove_dir_all(&tmp);
        return Err(Error("registry must contain `index/` and `packages/` directories".into()));
    }

    let mut backup = None;
    if registry.exists() {
        let b = home.join(format!("registry.backup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&b);
        if let Err(e) = fs::rename(&registry, &b) {
            let _ = fs::remove_dir_all(&tmp);
            return Err(Error(format!("cannot back up {}: {e}", registry.display())));
        }
        if let Err(e) = fs::rename(&tmp, &registry) {
            let _ = fs::rename(&b, &registry);
            let _ = fs::remove_dir_all(&tmp);
            return Err(Error(format!("cannot move synced registry into place: {e}")));
        }
        backup = Some(b);
    } else if let Err(e) = fs::rename(&tmp, &registry) {
        let _ = fs::remove_dir_all(&tmp);
        return Err(Error(format!("cannot move synced registry into place: {e}")));
    }
    Ok((registry, backup))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexFile {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub versions: Vec<IndexVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexVersion {
    pub version: String,
    #[serde(default)]
    pub checksum: String,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
}

impl IndexFile {
    pub fn latest(&self) -> Option<&IndexVersion> {
        self.versions.iter().max_by_key(|v| parse_version(&v.version).ok())
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedPkg {
    pub name: String,
    pub version: String,
    pub checksum: String,
    pub deps: BTreeMap<String, String>,
}

enum RegistrySource {
    Local { index_dir: PathBuf, packages_dir: PathBuf },
    Http { base: String },
}

pub struct Registry {
    source: RegistrySource,
}

/// Starter catalog written to the local registry the first time it is opened.
const SEED: &[(&str, &str, &[(&str, &[(&str, &str)])])] = &[
    ("serde", "Serialization and deserialization helpers", &[
        ("1.0.0", &[]),
        ("1.0.219", &[]),
    ]),
    ("http", "HTTP client and server utilities", &[
        ("0.2.0", &[]),
        ("0.3.0", &[("serde", "^1.0")]),
    ]),
    ("json", "JSON encoding and decoding", &[
        ("1.0.0", &[("serde", "^1.0")]),
    ]),
    ("math", "Math helpers", &[
        ("0.1.0", &[]),
        ("0.2.0", &[]),
    ]),
    ("text", "Text utilities", &[
        ("1.0.0", &[]),
    ]),
];

impl Registry {
    /// Open the configured registry: hosted HTTP registry (default) or a local directory
    /// when `FORGE_REGISTRY` / `<forge_home>/registry-url` points to a git URL or local path.
    pub fn open() -> Result<Registry> {
        let url = registry_url()?;
        if is_http_registry(&url) {
            Ok(Registry::open_http(&url))
        } else {
            Registry::open_at(&forge_home()?.join("registry"))
        }
    }

    pub fn open_http(base: &str) -> Registry {
        Registry {
            source: RegistrySource::Http { base: base.trim().trim_end_matches('/').to_string() },
        }
    }

    pub fn open_at(base: &Path) -> Result<Registry> {
        let reg = Registry {
            source: RegistrySource::Local {
                index_dir: base.join("index"),
                packages_dir: base.join("packages"),
            },
        };
        if let RegistrySource::Local { index_dir, .. } = &reg.source {
            if !index_dir.is_dir() {
                reg.seed()?;
            }
        }
        Ok(reg)
    }

    fn seed(&self) -> Result<()> {
        let RegistrySource::Local { index_dir, packages_dir } = &self.source else {
            return Ok(());
        };
        fs::create_dir_all(index_dir)?;
        fs::create_dir_all(packages_dir)?;
        for (name, description, versions) in SEED {
            let mut index = IndexFile {
                name: (*name).into(),
                description: (*description).into(),
                versions: Vec::new(),
            };
            for (version, deps) in *versions {
                let payload = format!("// {name} {version}\n// {description}\n");
                let checksum = format!("sha256:{}", sha256_hex(payload.as_bytes()));
                fs::write(packages_dir.join(format!("{name}-{version}.emb")), &payload)?;
                index.versions.push(IndexVersion {
                    version: (*version).into(),
                    checksum,
                    dependencies: deps.iter().map(|(n, r)| (n.to_string(), r.to_string())).collect(),
                });
            }
            let text = toml::to_string_pretty(&index).map_err(|e| Error(e.to_string()))?;
            fs::write(index_dir.join(format!("{name}.toml")), text)?;
        }
        Ok(())
    }

    pub fn load(&self, name: &str) -> Result<Option<IndexFile>> {
        match &self.source {
            RegistrySource::Local { index_dir, .. } => {
                let path = index_dir.join(format!("{name}.toml"));
                if !path.is_file() {
                    return Ok(None);
                }
                let text = fs::read_to_string(&path)?;
                Ok(Some(toml::from_str(&text).map_err(|e| Error(format!("invalid registry index `{}`: {e}", path.display())))?))
            }
            RegistrySource::Http { base } => {
                let url = format!("{base}/api/v1/packages/{name}");
                let resp = http_get(&url)?;
                if resp.status == 404 {
                    return Ok(None);
                }
                if resp.status != 200 {
                    return Err(api_error(&url, &resp));
                }
                Ok(Some(parse_detail(&resp.body)?))
            }
        }
    }

    pub fn list(&self) -> Result<Vec<IndexFile>> {
        match &self.source {
            RegistrySource::Local { index_dir, .. } => {
                let mut out = Vec::new();
                for entry in fs::read_dir(index_dir)? {
                    let path = entry?.path();
                    if path.extension().is_some_and(|e| e == "toml") {
                        let text = fs::read_to_string(&path)?;
                        if let Ok(index) = toml::from_str::<IndexFile>(&text) {
                            out.push(index);
                        }
                    }
                }
                out.sort_by(|a, b| a.name.cmp(&b.name));
                Ok(out)
            }
            RegistrySource::Http { base } => {
                let mut out = Vec::new();
                let mut page = 1u64;
                loop {
                    let url = format!("{base}/api/v1/packages?limit=50&page={page}");
                    let resp = http_get(&url)?;
                    if resp.status != 200 {
                        return Err(api_error(&url, &resp));
                    }
                    let list: ApiList = serde_json::from_slice(&resp.body)
                        .map_err(|e| Error(format!("invalid registry response: {e}")))?;
                    for item in &list.packages {
                        out.push(list_item_to_index(item));
                    }
                    if list.packages.is_empty() || (page * 50) >= list.total {
                        break;
                    }
                    page += 1;
                }
                Ok(out)
            }
        }
    }

    pub fn search(&self, query: &str) -> Result<Vec<IndexFile>> {
        match &self.source {
            RegistrySource::Http { base } => {
                let url = format!("{base}/api/v1/packages?limit=50&q={}", encode_query(query));
                let resp = http_get(&url)?;
                if resp.status != 200 {
                    return Err(api_error(&url, &resp));
                }
                let list: ApiList = serde_json::from_slice(&resp.body)
                    .map_err(|e| Error(format!("invalid registry response: {e}")))?;
                Ok(list.packages.iter().map(list_item_to_index).collect())
            }
            RegistrySource::Local { .. } => {
                let q = query.to_lowercase();
                Ok(self
                    .list()?
                    .into_iter()
                    .filter(|i| i.name.to_lowercase().contains(&q) || i.description.to_lowercase().contains(&q))
                    .collect())
            }
        }
    }

    fn payload(&self, name: &str, version: &str) -> Result<Vec<u8>> {
        match &self.source {
            RegistrySource::Local { packages_dir, .. } => {
                let path = packages_dir.join(format!("{name}-{version}.emb"));
                fs::read(&path).map_err(|e| Error(format!("cannot read {}: {e}", path.display())))
            }
            RegistrySource::Http { base } => {
                let url = format!("{base}/api/v1/packages/{name}/{version}/download");
                let resp = http_get(&url)?;
                if resp.status != 200 {
                    return Err(api_error(&url, &resp));
                }
                Ok(resp.body)
            }
        }
    }
}

fn list_item_to_index(item: &ApiListItem) -> IndexFile {
    IndexFile {
        name: item.name.clone(),
        description: item.description.clone(),
        versions: item
            .latest_version
            .iter()
            .map(|v| IndexVersion {
                version: v.clone(),
                checksum: String::new(),
                dependencies: BTreeMap::new(),
            })
            .collect(),
    }
}

fn parse_version(v: &str) -> Result<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next().unwrap_or("");
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return Err(Error(format!("invalid version `{v}`")));
    }
    let n = |s: &str| s.parse::<u64>().map_err(|_| Error(format!("invalid version `{v}`")));
    Ok((n(parts[0])?, n(parts[1])?, n(parts[2])?))
}

/// Parse `X`, `X.Y`, or `X.Y.Z` into a triple; returns also how many parts were given.
fn parse_partial(s: &str) -> Result<((u64, u64, u64), usize)> {
    let parts: Vec<&str> = s.trim().split('.').collect();
    if parts.is_empty() || parts.len() > 3 {
        return Err(Error(format!("invalid version requirement `{s}`")));
    }
    let mut nums = [0u64; 3];
    for (i, p) in parts.iter().enumerate() {
        nums[i] = p.parse().map_err(|_| Error(format!("invalid version requirement `{s}`")))?;
    }
    Ok(((nums[0], nums[1], nums[2]), parts.len()))
}

/// Does `version` satisfy `req`? Supports `*`, `^`, `~`, `=`, comparisons, and comma lists.
pub fn matches_req(version: &str, req: &str) -> bool {
    let Ok(v) = parse_version(version) else { return false };
    let req = req.trim();
    if req.is_empty() {
        return false;
    }
    req.split(',').all(|part| matches_one(v, part.trim()))
}

fn matches_one(v: (u64, u64, u64), part: &str) -> bool {
    if part == "*" {
        return true;
    }
    for (prefix, op) in [(">=", 0), ("<=", 1), (">", 2), ("<", 3), ("=", 4)] {
        if let Some(rest) = part.strip_prefix(prefix) {
            let (base, _) = match parse_partial(rest) {
                Ok(b) => b,
                Err(_) => return false,
            };
            return match op {
                0 => v >= base,
                1 => v <= base,
                2 => v > base,
                3 => v < base,
                _ => v == base,
            };
        }
    }
    if let Some(rest) = part.strip_prefix('^') {
        let (b, _) = match parse_partial(rest) {
            Ok(b) => b,
            Err(_) => return false,
        };
        let upper = if b.0 > 0 {
            (b.0 + 1, 0, 0)
        } else if b.1 > 0 {
            (0, b.1 + 1, 0)
        } else {
            (0, 0, b.2 + 1)
        };
        return v >= b && v < upper;
    }
    if let Some(rest) = part.strip_prefix('~') {
        let (b, _) = match parse_partial(rest) {
            Ok(b) => b,
            Err(_) => return false,
        };
        return v >= b && v < (b.0, b.1 + 1, 0);
    }
    let (b, count) = match parse_partial(part) {
        Ok(b) => b,
        Err(_) => return false,
    };
    match count {
        1 => v >= b && v < (b.0 + 1, 0, 0),
        2 => v >= b && v < (b.0, b.1 + 1, 0),
        _ => v == b,
    }
}

/// Backtracking resolver: picks the highest version satisfying every requirement.
fn solve(
    reg: &Registry,
    selected: BTreeMap<String, ResolvedPkg>,
    pending: Vec<(String, String, String)>,
) -> std::result::Result<BTreeMap<String, ResolvedPkg>, String> {
    for (name, req, from) in &pending {
        if let Some(sel) = selected.get(name) {
            if !matches_req(&sel.version, req) {
                return Err(format!(
                    "`{name}` {req} (required by {from}) conflicts with selected `{name}` {}",
                    sel.version
                ));
            }
        }
    }
    let Some(idx) = pending.iter().position(|(n, _, _)| !selected.contains_key(n)) else {
        return Ok(selected);
    };
    let name = pending[idx].0.clone();
    let constraints: Vec<(String, String)> = pending
        .iter()
        .filter(|(n, _, _)| n == &name)
        .map(|(_, r, f)| (r.clone(), f.clone()))
        .collect();
    let mut rest = pending;
    rest.remove(idx);

    let index = reg
        .load(&name)
        .map_err(|e| e.0)?
        .ok_or_else(|| format!("package `{name}` not found in registry (required by {})", constraints[0].1))?;
    let mut candidates: Vec<&IndexVersion> = index
        .versions
        .iter()
        .filter(|v| constraints.iter().all(|(r, _)| matches_req(&v.version, r)))
        .collect();
    candidates.sort_by(|a, b| parse_version(&b.version).ok().cmp(&parse_version(&a.version).ok()));
    if candidates.is_empty() {
        let wanted: Vec<String> = constraints
            .iter()
            .map(|(r, f)| format!("`{r}` (required by {f})"))
            .collect();
        return Err(format!("no version of `{name}` satisfies {}", wanted.join(", ")));
    }

    let mut last_err = String::new();
    for cand in candidates {
        let mut next_selected = selected.clone();
        next_selected.insert(
            name.clone(),
            ResolvedPkg {
                name: name.clone(),
                version: cand.version.clone(),
                checksum: cand.checksum.clone(),
                deps: cand.dependencies.clone(),
            },
        );
        let mut next_pending = rest.clone();
        for (dn, dr) in &cand.dependencies {
            next_pending.push((dn.clone(), dr.clone(), format!("{name} {}", cand.version)));
        }
        match solve(reg, next_selected, next_pending) {
            Ok(solved) => return Ok(solved),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

pub fn resolve(reg: &Registry, manifest: &Manifest) -> Result<BTreeMap<String, ResolvedPkg>> {
    let pending: Vec<(String, String, String)> = manifest
        .dependencies
        .iter()
        .map(|(n, r)| (n.clone(), r.clone(), "the project".to_string()))
        .collect();
    solve(reg, BTreeMap::new(), pending).map_err(Error)
}

fn lock_satisfies(reg: &Registry, manifest: &Manifest, lock: &Lockfile) -> Option<BTreeMap<String, ResolvedPkg>> {
    let mut resolved = BTreeMap::new();
    for p in &lock.package {
        let index = reg.load(&p.name).ok()??;
        let entry = index.versions.iter().find(|v| v.version == p.version)?;
        if entry.checksum != p.checksum && !entry.checksum.is_empty() {
            return None;
        }
        resolved.insert(
            p.name.clone(),
            ResolvedPkg {
                name: p.name.clone(),
                version: p.version.clone(),
                checksum: p.checksum.clone(),
                deps: entry.dependencies.clone(),
            },
        );
    }
    for (name, req) in &manifest.dependencies {
        let p = resolved.get(name)?;
        if !matches_req(&p.version, req) {
            return None;
        }
    }
    for p in resolved.values() {
        for (dn, dr) in &p.deps {
            let d = resolved.get(dn)?;
            if !matches_req(&d.version, dr) {
                return None;
            }
        }
    }
    Some(resolved)
}

/// Project directory where installed package modules are unpacked.
fn deps_dir(dir: &Path) -> PathBuf {
    dir.join(".forge").join("deps")
}

fn bar_enabled() -> bool {
    match std::env::var("FORGE_COLOR").ok().as_deref() {
        Some("always") | Some("1") => true,
        Some("never") | Some("0") => false,
        _ => std::io::stderr().is_terminal(),
    }
}

fn bar_color() -> bool {
    match std::env::var("FORGE_COLOR").ok().as_deref() {
        Some("always") | Some("1") => return true,
        Some("never") | Some("0") => return false,
        _ => {}
    }
    if std::env::var_os("NO_COLOR").map_or(false, |v| !v.is_empty()) {
        return false;
    }
    true
}

/// Show a spinner line while dependencies resolve. The progress bar replaces it.
pub fn show_spinner() {
    if !bar_enabled() {
        return;
    }
    let mut err = std::io::stderr().lock();
    if bar_color() {
        let _ = write!(
            err,
            "\r\x1b[2K  \x1b[36m⠋\x1b[0m \x1b[2mResolving dependencies...\x1b[0m"
        );
    } else {
        let _ = write!(err, "\r\x1b[2K  Resolving dependencies...");
    }
    let _ = err.flush();
}

/// Draw one slim progress line on stderr. `finish` ends the line.
fn draw_progress(done: usize, total: usize, label: &str, finish: bool) {
    if !bar_enabled() {
        return;
    }
    const WIDTH: usize = 38;
    let filled = if total == 0 { WIDTH } else { (done * WIDTH) / total };
    let pct = if total == 0 { 100 } else { (done * 100) / total };
    let mut err = std::io::stderr().lock();
    if bar_color() {
        let solid = "━".repeat(filled);
        let empty = "─".repeat(WIDTH - filled);
        let line = if filled >= WIDTH {
            format!(
                "\r\x1b[2K  \x1b[36m{solid}\x1b[0m \x1b[1;36m{pct:>3}%\x1b[0m \x1b[2m{done}/{total}  {label}\x1b[0m"
            )
        } else {
            format!(
                "\r\x1b[2K  \x1b[36m{solid}\x1b[0m\x1b[2m{empty}\x1b[0m \x1b[1m{pct:>3}%\x1b[0m \x1b[2m{done}/{total}  {label}\x1b[0m"
            )
        };
        let _ = write!(err, "{line}");
    } else {
        let bar: String = format!("{}{}", "#".repeat(filled), "-".repeat(WIDTH - filled));
        let _ = write!(err, "\r\x1b[2K  {bar} {pct:>3}% {done}/{total}  {label}");
    }
    if finish {
        let _ = writeln!(err);
    }
    let _ = err.flush();
}

/// Move all entries from `from` into `to`, creating subdirectories as needed.
fn move_contents(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if src.is_dir() {
            fs::create_dir_all(&dst)?;
            move_contents(&src, &dst)?;
        } else if fs::rename(&src, &dst).is_err() {
            fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// Unpack a package archive into `.forge/deps/<name>/` so `emberc` can import it.
fn extract_package(dir: &Path, name: &str, archive: &Path) -> Result<()> {
    let deps = deps_dir(dir);
    fs::create_dir_all(&deps)?;
    let tmp = deps.join(format!(".extract-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    // GNU tar in Git Bash cannot use backslash paths, so pass forward slashes.
    let slash = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let output = Command::new("tar")
        .arg("-xzf")
        .arg(slash(archive))
        .arg("-C")
        .arg(slash(&tmp))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error(format!("cannot run `tar`: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = fs::remove_dir_all(&tmp);
        return Err(Error(format!("cannot unpack package `{name}`: {}", stderr.trim())));
    }
    // Module root: `<tmp>/src`, `<tmp>/<folder>/src`, or `<tmp>` itself.
    let root = if tmp.join("src").is_dir() {
        tmp.join("src")
    } else {
        let mut found = None;
        if let Ok(entries) = fs::read_dir(&tmp) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() && p.join("src").is_dir() {
                    found = Some(p.join("src"));
                    break;
                }
            }
        }
        found.unwrap_or_else(|| tmp.clone())
    };
    let dest = deps.join(name);
    let _ = fs::remove_dir_all(&dest);
    fs::create_dir_all(&dest)?;
    let result = move_contents(&root, &dest);
    let _ = fs::remove_dir_all(&tmp);
    result
}

fn install_resolved(reg: &Registry, dir: &Path, resolved: BTreeMap<String, ResolvedPkg>) -> Result<usize> {
    let deps = deps_dir(dir);
    let _ = fs::remove_dir_all(&deps);
    let total = resolved.len();
    let mut packages = Vec::new();
    if total > 0 {
        draw_progress(0, total, "preparing", false);
    }
    let fetched = (|| -> Result<()> {
        for (i, p) in resolved.values().enumerate() {
            let label = format!("{} {}", p.name, p.version);
            draw_progress(i, total, &label, false);
            let payload = reg.payload(&p.name, &p.version)?;
            let actual = format!("sha256:{}", sha256_hex(&payload));
            if !p.checksum.is_empty() && actual != p.checksum {
                return Err(Error(format!(
                    "checksum mismatch for `{} {}`: expected {}, got {actual}",
                    p.name, p.version, p.checksum
                )));
            }
            let cached = forge_cache::store(&actual, &payload)?;
            extract_package(dir, &p.name, &cached)?;
            packages.push(LockedPackage {
                name: p.name.clone(),
                version: p.version.clone(),
                source: REGISTRY_SOURCE.into(),
                checksum: actual,
            });
            draw_progress(i + 1, total, &label, i + 1 == total);
        }
        Ok(())
    })();
    if let Err(e) = fetched {
        if total > 0 && bar_enabled() {
            eprintln!();
        }
        return Err(e);
    }
    let lock = Lockfile { lock_version: 1, package: packages };
    lock.save(dir)?;
    Ok(lock.package.len())
}

/// Resolve (unless the lockfile is still valid) and install packages into the cache.
pub fn install(dir: &Path) -> Result<usize> {
    show_spinner();
    let manifest = Manifest::load(dir)?;
    let reg = Registry::open()?;
    let resolved = match Lockfile::load(dir)? {
        Some(lock) => match lock_satisfies(&reg, &manifest, &lock) {
            Some(r) => r,
            None => resolve(&reg, &manifest)?,
        },
        None => resolve(&reg, &manifest)?,
    };
    install_resolved(&reg, dir, resolved)
}

/// Re-resolve from scratch, ignoring the lockfile, then install.
pub fn update(dir: &Path) -> Result<usize> {
    show_spinner();
    let manifest = Manifest::load(dir)?;
    let reg = Registry::open()?;
    let resolved = resolve(&reg, &manifest)?;
    install_resolved(&reg, dir, resolved)
}

/// `forge add <name>` or `<name>@<req>`.
pub fn add(dir: &Path, spec: &str) -> Result<String> {
    let (name, req) = match spec.split_once('@') {
        Some((n, r)) => (n, Some(r.to_string())),
        None => (spec, None),
    };
    show_spinner();
    let mut manifest = Manifest::load(dir)?;
    let reg = Registry::open()?;
    let index = reg
        .load(name)?
        .ok_or_else(|| Error(format!("package `{name}` not found in registry")))?;
    let latest = index.latest().ok_or_else(|| Error(format!("package `{name}` has no versions")))?;
    let req = req.unwrap_or_else(|| format!("^{}", latest.version));
    manifest.dependencies.insert(name.to_string(), req.clone());
    manifest.save(dir)?;
    install(dir)?;
    Ok(req)
}

/// Remove a dependency from the manifest, then re-resolve and update the lockfile.
pub fn remove(dir: &Path, name: &str) -> Result<()> {
    let mut manifest = Manifest::load(dir)?;
    if manifest.dependencies.remove(name).is_none() {
        return Err(Error(format!("`{name}` is not a dependency")));
    }
    manifest.save(dir)?;
    install(dir)?;
    Ok(())
}

/// Pack the current project and upload it to the registry as `name@version`.
pub fn publish(dir: &Path) -> Result<String> {
    let manifest = Manifest::load(dir)?;
    let token = api_token()?;
    let base = registry_url()?;
    let name = &manifest.package.name;
    let version = &manifest.package.version;
    let archive = std::env::temp_dir().join(format!(
        "{name}-{version}-{}.tar.gz",
        std::process::id()
    ));
    let _ = fs::remove_file(&archive);
    let slash = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let mut tar_cmd = Command::new("tar");
    tar_cmd.arg("-czf").arg(slash(&archive));
    for pat in ["./.git", ".git", "./target", "target", "./.forge", ".forge"] {
        tar_cmd.arg(format!("--exclude={pat}"));
    }
    tar_cmd.arg("-C").arg(slash(dir)).arg(".");
    let out = tar_cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error(format!("cannot run `tar`: {e}")))?;
    if !out.status.success() {
        let _ = fs::remove_file(&archive);
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(Error(format!(
            "cannot build package archive: {}",
            stderr.trim()
        )));
    }
    let url = format!("{}/api/v1/packages", base.trim_end_matches('/'));
    let resp = curl_request(&[
        "-sS".into(),
        "-X".into(),
        "POST".into(),
        url.clone(),
        "-H".into(),
        format!("Authorization: Bearer {token}"),
        "-F".into(),
        format!("archive=@{}", slash(&archive)),
        "-w".into(),
        "\n%{http_code}".into(),
    ]);
    let _ = fs::remove_file(&archive);
    let resp = resp?;
    if resp.status != 201 && resp.status != 200 {
        return Err(api_error(&url, &resp));
    }
    Ok(format!("{name}@{version}"))
}

/// Delete a package (`name`) or one version (`name@version`) from the registry.
pub fn delete(spec: &str) -> Result<String> {
    let token = api_token()?;
    let base = registry_url()?.trim_end_matches('/').to_string();
    let (name, version) = match spec.split_once('@') {
        Some((n, v)) => (n, Some(v)),
        None => (spec, None),
    };
    let url = match version {
        Some(v) => format!("{base}/api/v1/packages/{name}/{v}"),
        None => format!("{base}/api/v1/packages/{name}"),
    };
    let resp = curl_request(&[
        "-sS".into(),
        "-X".into(),
        "DELETE".into(),
        url.clone(),
        "-H".into(),
        format!("Authorization: Bearer {token}"),
        "-w".into(),
        "\n%{http_code}".into(),
    ])?;
    if resp.status != 200 {
        return Err(api_error(&url, &resp));
    }
    Ok(match version {
        Some(v) => format!("Deleted `{name}` {v}"),
        None => format!("Deleted package `{name}`"),
    })
}

pub fn search(query: &str) -> Result<Vec<IndexFile>> {
    Registry::open()?.search(query)
}

pub fn info(name: &str) -> Result<IndexFile> {
    let reg = Registry::open()?;
    reg.load(name)?.ok_or_else(|| Error(format!("package `{name}` not found in registry")))
}

/// Render the dependency tree from the lockfile (resolving on the fly if absent).
pub fn tree(dir: &Path) -> Result<String> {
    let manifest = Manifest::load(dir)?;
    let reg = Registry::open()?;
    let lock = Lockfile::load(dir)?;
    let resolved = match lock {
        Some(lock) => match lock_satisfies(&reg, &manifest, &lock) {
            Some(r) => r,
            None => resolve(&reg, &manifest)?,
        },
        None => resolve(&reg, &manifest)?,
    };
    let mut out = format!("{} v{}\n", manifest.package.name, manifest.package.version);
    let deps: Vec<&String> = manifest.dependencies.keys().collect();
    let mut seen = BTreeSet::new();
    for (i, name) in deps.iter().enumerate() {
        render_node(name, "", i + 1 == deps.len(), &resolved, &mut seen, &mut out);
    }
    Ok(out)
}

fn render_node(
    name: &str,
    prefix: &str,
    last: bool,
    resolved: &BTreeMap<String, ResolvedPkg>,
    seen: &mut BTreeSet<String>,
    out: &mut String,
) {
    let Some(p) = resolved.get(name) else { return };
    let branch = if last { "└── " } else { "├── " };
    let cycle = !seen.insert(name.to_string());
    out.push_str(&format!(
        "{prefix}{branch}{} v{}{}\n",
        p.name,
        p.version,
        if cycle { " (*)" } else { "" }
    ));
    if cycle {
        return;
    }
    let child_prefix = format!("{prefix}{}", if last { "    " } else { "│   " });
    let children: Vec<&String> = p.deps.keys().filter(|d| resolved.contains_key(*d)).collect();
    for (i, child) in children.iter().enumerate() {
        render_node(child, &child_prefix, i + 1 == children.len(), resolved, seen, out);
    }
    seen.remove(name);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirements_match_expected_versions() {
        assert!(matches_req("1.2.3", "^1.0"));
        assert!(!matches_req("2.0.0", "^1.0"));
        assert!(matches_req("1.0.219", "^1.0"));
        assert!(matches_req("0.2.5", "^0.2"));
        assert!(!matches_req("0.3.0", "^0.2"));
        assert!(matches_req("1.2.9", "~1.2"));
        assert!(!matches_req("1.3.0", "~1.2"));
        assert!(matches_req("1.2.3", "=1.2.3"));
        assert!(matches_req("1.2.3", ">=1.0, <2.0"));
        assert!(!matches_req("2.0.0", ">=1.0, <2.0"));
        assert!(matches_req("9.9.9", "*"));
    }

    #[test]
    fn resolves_transitive_dependencies_and_conflicts() {
        let base = std::env::temp_dir().join(format!("forge-pkg-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let reg = Registry::open_at(&base).unwrap();

        let mut manifest: Manifest = toml::from_str(
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2026\"\n[dependencies]\nhttp = \"^0.3\"\n",
        )
        .unwrap();
        manifest.validate().unwrap();
        let resolved = resolve(&reg, &manifest).unwrap();
        assert_eq!(resolved["http"].version, "0.3.0");
        assert_eq!(resolved["serde"].version, "1.0.219");

        manifest.dependencies.insert("serde".into(), "^2.0".into());
        assert!(resolve(&reg, &manifest).is_err());

        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn http_registry_loads_index_and_payload() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let payload = b"fake-archive-bytes";
        let checksum = format!("sha256:{}", sha256_hex(payload));
        let detail = format!(
            concat!(
                "{{\"package\":{{\"name\":\"demo\",\"description\":\"Demo package\",",
                "\"versions\":[",
                "{{\"version\":\"1.0.0\",\"checksum\":\"{}\",\"yanked\":false,\"dependencies\":{{\"serde\":\"^1.0\"}}}},",
                "{{\"version\":\"2.0.0\",\"checksum\":\"sha256:00\",\"yanked\":true,\"dependencies\":{{}}}}",
                "]}}}}"
            ),
            checksum
        );
        let listing = "{\"packages\":[{\"name\":\"demo\",\"description\":\"Demo package\",\"latestVersion\":\"1.0.0\"}],\"total\":1,\"page\":1,\"limit\":100}";
        let detail_for_server = detail.clone();
        let payload_for_server = payload.to_vec();
        let server = std::thread::spawn(move || {
            for _ in 0..4 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("");
                let (status, body): (&str, &[u8]) = if path == "/api/v1/packages/demo" {
                    ("200 OK", detail_for_server.as_bytes())
                } else if path == "/api/v1/packages/demo/1.0.0/download" {
                    ("200 OK", &payload_for_server)
                } else if path.starts_with("/api/v1/packages?") {
                    ("200 OK", listing.as_bytes())
                } else {
                    ("404 Not Found", b"{\"error\":\"not found\"}")
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });

        let base = format!("http://{addr}");
        let reg = Registry::open_http(&base);
        let index = reg.load("demo").unwrap().unwrap();
        assert_eq!(index.versions.len(), 1);
        assert_eq!(index.versions[0].version, "1.0.0");
        assert_eq!(index.versions[0].dependencies["serde"], "^1.0");
        assert!(reg.load("missing").unwrap().is_none());
        let found = reg.search("demo").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].latest().unwrap().version, "1.0.0");
        let bytes = reg.payload("demo", "1.0.0").unwrap();
        assert_eq!(format!("sha256:{}", sha256_hex(&bytes)), checksum);
        server.join().unwrap();
    }

    #[test]
    fn syncs_git_registry_and_pulls_updates() {
        let base = std::env::temp_dir().join(format!("forge-sync-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("remote");
        let home = base.join("home");
        fs::create_dir_all(src.join("index")).unwrap();
        fs::create_dir_all(src.join("packages")).unwrap();
        fs::write(
            src.join("index/demo.toml"),
            "name = \"demo\"\ndescription = \"demo package\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        fs::write(src.join("packages/demo-1.0.0.emb"), "// demo\n").unwrap();
        let run = |dir: &Path, args: &[&str]| {
            let ok = Command::new("git").current_dir(dir).args(args).status().unwrap().success();
            assert!(ok, "git {args:?} failed");
        };
        run(&src, &["init", "-q"]);
        run(&src, &["config", "user.email", "test@example.com"]);
        run(&src, &["config", "user.name", "test"]);
        run(&src, &["add", "."]);
        run(&src, &["commit", "-q", "-m", "initial"]);

        let prev_home = std::env::var_os("FORGE_HOME");
        unsafe { std::env::set_var("FORGE_HOME", &home) };
        // Existing non-git registry is backed up, not deleted.
        fs::create_dir_all(home.join("registry/index")).unwrap();
        fs::write(home.join("registry/index/old.toml"), "name = \"old\"\n").unwrap();

        let url = src.to_string_lossy().to_string();
        let (reg, backup) = sync_registry(&url).unwrap();
        assert_eq!(reg, home.join("registry"));
        assert!(reg.join("index/demo.toml").is_file());
        assert!(backup.unwrap().join("index/old.toml").is_file());

        fs::write(src.join("index/new.toml"), "name = \"new\"\n").unwrap();
        run(&src, &["add", "."]);
        run(&src, &["commit", "-q", "-m", "update"]);
        let (_, backup) = sync_registry(&url).unwrap();
        assert!(backup.is_none());
        assert!(reg.join("index/new.toml").is_file());

        match prev_home {
            Some(v) => unsafe { std::env::set_var("FORGE_HOME", v) },
            None => unsafe { std::env::remove_var("FORGE_HOME") },
        }
        let _ = fs::remove_dir_all(&base);
    }
}
