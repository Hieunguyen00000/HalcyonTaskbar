//! Update policy compatible with the v5.5 feed. The Rust binary does not install
//! the published C# `AudioTaskbar.exe` over itself. Shared checks (semver, SHA-256,
//! store edition, dev checkout, silent install) follow `AutoUpdater` / `UpdatePolicy`.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// User-facing Vietnamese strings from v5.5 (`Strings.Upd*`). They never include a repo or URL.
pub const MSG_NO_RELEASE: &str = "Hiện chưa có bản phát hành mới.";
pub const MSG_CANNOT_CHECK: &str = "Không thể kiểm tra cập nhật lúc này.";
pub const MSG_INVALID: &str = "Bản cập nhật không hợp lệ nên đã được bỏ qua.";
pub const MSG_NO_CHECKSUM: &str = "Bản cập nhật chưa có mã kiểm tra SHA-256 nên không được tự cài.";
pub const MSG_CHECKSUM_MISMATCH: &str =
    "Tệp cập nhật bị hỏng hoặc bị thay đổi (SHA-256 không khớp) — đã hủy cập nhật.";

pub const RUST_ASSET_NAME: &str = "halcyon-taskbar.exe";
pub const RUST_STAGE_FILE: &str = "halcyon-taskbar.exe.download";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemVer {
    pub major: i32,
    pub minor: i32,
    pub patch: i32,
    pub pre: String,
}

impl SemVer {
    pub fn parse(text: &str) -> Option<Self> {
        let mut s = text.trim();
        if s.is_empty() {
            return None;
        }
        if s.starts_with('v') || s.starts_with('V') {
            s = &s[1..];
        }
        if let Some(i) = s.find('+') {
            s = &s[..i];
        }
        let (s, pre) = if let Some(i) = s.find('-') {
            let pre = &s[i + 1..];
            if pre.is_empty() {
                return None;
            }
            (&s[..i], pre.to_string())
        } else {
            (s, String::new())
        };
        let parts: Vec<&str> = s.split('.').collect();
        if parts.len() < 2 || parts.len() > 4 {
            return None;
        }
        let mut nums = [0; 3];
        for (i, p) in parts.iter().enumerate() {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let n: i32 = p.parse().ok()?;
            if i < 3 {
                nums[i] = n;
            }
        }
        Some(Self { major: nums[0], minor: nums[1], patch: nums[2], pre })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SemVer {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        let c = self.major.cmp(&o.major).then(self.minor.cmp(&o.minor)).then(self.patch.cmp(&o.patch));
        if c != std::cmp::Ordering::Equal {
            return c;
        }
        if self.pre.is_empty() && o.pre.is_empty() {
            return std::cmp::Ordering::Equal;
        }
        if self.pre.is_empty() {
            return std::cmp::Ordering::Greater;
        }
        if o.pre.is_empty() {
            return std::cmp::Ordering::Less;
        }
        let a: Vec<&str> = self.pre.split('.').collect();
        let b: Vec<&str> = o.pre.split('.').collect();
        for i in 0..a.len().min(b.len()) {
            let an = a[i].parse::<i32>();
            let bn = b[i].parse::<i32>();
            let c = match (an, bn) {
                (Ok(ai), Ok(bi)) => ai.cmp(&bi),
                (Ok(_), Err(_)) => std::cmp::Ordering::Less,
                (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
                _ => a[i].cmp(b[i]),
            };
            if c != std::cmp::Ordering::Equal {
                return c;
            }
        }
        a.len().cmp(&b.len())
    }
}

impl std::fmt::Display for SemVer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            write!(f, "-{}", self.pre)?;
        }
        Ok(())
    }
}

/// Assembly informational version. The crate is v5.5.0, which is 5.3 or newer.
pub fn app_version() -> &'static str {
    crate::VERSION
}

pub fn message_up_to_date(current: &SemVer) -> String {
    format!("Bạn đang dùng bản mới nhất (v{current}).")
}

pub fn message_available(version: &SemVer) -> String {
    format!("Có bản mới v{version}.")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: SemVer,
    pub setup_url: String,
    pub setup_name: String,
    pub sha256: Option<String>,
    pub notes: String,
    pub page_url: String,
}

impl UpdateInfo {
    pub fn is_portable(&self) -> bool {
        !self.setup_name.to_ascii_lowercase().starts_with("audiotaskbar-setup-")
    }

    /// The published GitHub asset is the C# app. A Rust build only accepts an asset
    /// whose file name is its own (`halcyon-taskbar.exe`), so it cannot replace AudioTaskbar.exe.
    pub fn compatible_with_rust_build(&self) -> bool {
        self.setup_name.eq_ignore_ascii_case("halcyon-taskbar.exe")
    }
}

pub fn should_check_on_launch(auto_update: bool, store_edition: bool) -> bool {
    !store_edition && auto_update
}

pub fn should_install(manual: bool, install_requested: bool, silent_install: bool, dev_checkout: bool) -> bool {
    install_requested || (!manual && silent_install && !dev_checkout)
}

pub fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex_encode(&h.finalize())
}

pub fn verify_sha256(bytes: &[u8], expected: &str) -> bool {
    is_sha256_hex(expected) && sha256_hex(bytes).eq_ignore_ascii_case(expected)
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xf) as usize] as char);
    }
    s
}

pub fn parse_sha256_sums(text: &str, file_name: &str) -> Option<String> {
    for raw in text.split('\n') {
        let line = raw.trim();
        if line.len() < 66 {
            continue;
        }
        let hash = &line[..64];
        if !is_sha256_hex(hash) {
            continue;
        }
        let name = line[64..].trim().trim_start_matches('*').trim();
        let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
        if name.eq_ignore_ascii_case(file_name) || file.eq_ignore_ascii_case(file_name) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn first_str<'a>(v: &'a serde_json::Value, names: &[&str]) -> Option<&'a str> {
    for n in names {
        if let Some(s) = v.get(*n).and_then(|x| x.as_str()) {
            return Some(s);
        }
    }
    None
}

fn file_name_only(name: &str) -> &str {
    let name = name.split(['?', '#']).next().unwrap_or(name);
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

fn is_well_formed_absolute(url: &str) -> bool {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else { return false };
    !scheme.is_empty() && scheme.bytes().all(|b| b.is_ascii_alphabetic()) && !rest.is_empty()
}

/// Resolve a relative `latest.json` download URL the way `Uri.TryCreate(base, relative)` does:
/// the last path segment of the feed URL is replaced.
fn resolve_against(base: &str, relative: &str) -> Option<String> {
    let base = base.trim();
    let (scheme, rest) = if let Some(r) = base.strip_prefix("https://") {
        ("https", r)
    } else if let Some(r) = base.strip_prefix("http://") {
        ("http", r)
    } else {
        return None;
    };
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if host.is_empty() {
        return None;
    }
    let path = path.split(['?', '#']).next().unwrap_or(path);
    if relative.starts_with('/') {
        return Some(format!("{scheme}://{host}{relative}"));
    }
    let dir = match path.rfind('/') {
        Some(i) => &path[..=i],
        None => "/",
    };
    Some(format!("{scheme}://{host}{dir}{relative}"))
}

/// `latest.json` manifest. `base_url` resolves a relative `downloadUrl` (static feed).
pub fn parse_manifest(text: &str, base_url: Option<&str>) -> Result<UpdateInfo, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("invalid release data: {e}"))?;
    let ver_s = first_str(&v, &["version", "tag", "tag_name"]).ok_or("latest.json: missing or invalid 'version'.")?;
    let version = SemVer::parse(ver_s).ok_or("latest.json: missing or invalid 'version'.")?;
    let mut url = first_str(&v, &["downloadUrl", "url", "setupUrl"]).unwrap_or("").to_string();
    if !url.is_empty() {
        if let Some(base) = base_url {
            if !is_well_formed_absolute(&url) {
                if let Some(abs) = resolve_against(base, &url) {
                    url = abs;
                }
            }
        }
    }
    let name = match first_str(&v, &["fileName", "name"]) {
        Some(n) => n.to_string(),
        None => file_name_only(&url).to_string(),
    };
    let sha = first_str(&v, &["sha256", "checksum"]).map(|s| s.to_string());
    if let Some(sha) = &sha {
        if !is_sha256_hex(sha) {
            return Err("latest.json: invalid sha256.".into());
        }
    }
    let notes = first_str(&v, &["notes", "body"]).unwrap_or("").to_string();
    let page = first_str(&v, &["pageUrl", "html_url"]).unwrap_or("").to_string();
    Ok(UpdateInfo {
        version,
        setup_url: url,
        setup_name: name,
        sha256: sha.map(|s| s.to_ascii_lowercase()),
        notes,
        page_url: page,
    })
}

pub fn parse_latest_json(text: &str) -> Result<UpdateInfo, String> {
    parse_manifest(text, None)
}

pub fn verify_sha256_file(path: &Path, expected: Option<&str>) -> bool {
    let Some(expected) = expected else { return false };
    let Ok(bytes) = std::fs::read(path) else { return false };
    verify_sha256(&bytes, expected)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    UpToDate,
    UpdateAvailable,
    NotFound,
    NoCompatibleAsset,
    Disabled,
    Forbidden,
    NoAsset,
    Offline,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateCheckResult {
    pub status: UpdateStatus,
    pub info: Option<UpdateInfo>,
    pub message: String,
    pub detail: String,
}

fn fail(status: UpdateStatus, detail: impl Into<String>) -> UpdateCheckResult {
    let message = match status {
        UpdateStatus::NotFound | UpdateStatus::NoAsset => MSG_NO_RELEASE.to_string(),
        _ => MSG_CANNOT_CHECK.to_string(),
    };
    UpdateCheckResult { status, info: None, message, detail: detail.into() }
}

/// HTTP status mapping from `AutoUpdater.HttpFailure`. 401, 403, and 429 are `Forbidden`.
pub fn http_failure(code: u16, what: &str) -> Option<UpdateCheckResult> {
    match code {
        404 => Some(fail(
            UpdateStatus::NotFound,
            format!("404 {what} (no release yet, or the repo is Private: anonymous users cannot read it)"),
        )),
        401 | 403 | 429 => Some(fail(UpdateStatus::Forbidden, format!("{code} {what} (GitHub rate limit or Private repo)"))),
        c if c >= 400 => Some(fail(UpdateStatus::Error, format!("HTTP {c} {what}"))),
        _ => None,
    }
}

pub fn network_failure(detail: &str) -> UpdateCheckResult {
    fail(UpdateStatus::Offline, format!("network: {detail}"))
}

pub fn timeout_failure() -> UpdateCheckResult {
    fail(UpdateStatus::Offline, "timeout")
}

/// A failed connect (refused, DNS, timeout, reset) is offline, matching `HttpRequestException`.
pub fn classify_connectivity_error(_err: &std::io::Error) -> UpdateStatus {
    UpdateStatus::Offline
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallDecision {
    InstallRustBinary,
    RefuseStore,
    RefuseCsharpAsset,
    RefuseMissingChecksum,
    RefuseChecksumMismatch,
    RefuseNotNewer,
    UpToDate,
}

/// The Rust build only installs `halcyon-taskbar.exe` after a SHA-256 match.
/// It never replaces `AudioTaskbar.exe` or a Store package.
pub fn decide_install(store: bool, current: &SemVer, info: &UpdateInfo, bytes: Option<&[u8]>) -> InstallDecision {
    if store {
        return InstallDecision::RefuseStore;
    }
    let name = info.setup_name.to_ascii_lowercase();
    if name.starts_with("audiotaskbar") || name.contains("audiotaskbar-setup") {
        return InstallDecision::RefuseCsharpAsset;
    }
    if !info.compatible_with_rust_build() {
        return InstallDecision::RefuseCsharpAsset;
    }
    if &info.version <= current {
        return if &info.version == current { InstallDecision::UpToDate } else { InstallDecision::RefuseNotNewer };
    }
    let Some(expected) = info.sha256.as_deref().filter(|s| is_sha256_hex(s)) else {
        return InstallDecision::RefuseMissingChecksum;
    };
    match bytes {
        None => InstallDecision::InstallRustBinary,
        Some(buf) if verify_sha256(buf, expected) => InstallDecision::InstallRustBinary,
        Some(_) => InstallDecision::RefuseChecksumMismatch,
    }
}

/// Stage path under the shared AppData folder. The running image is replaced only when this name matches.
/// Write a verified Rust binary into `dir`. Refuses any other asset name and a bad checksum.
/// The file is `halcyon-taskbar.exe.download` so it cannot replace a running `AudioTaskbar.exe`.
pub fn commit_download(dir: &Path, asset_name: &str, bytes: &[u8], sha: &str) -> Result<PathBuf, String> {
    // Only the file name is considered, so a `..\Windows\...` asset cannot escape `dir`.
    // The written name is always `halcyon-taskbar.exe.download`.
    let base = file_name_only(asset_name.trim());
    if base.is_empty() || !base.to_ascii_lowercase().ends_with(".exe") || stage_name(base).is_none() {
        return Err("refused asset".into());
    }
    if !verify_sha256(bytes, sha) {
        return Err(MSG_CHECKSUM_MISMATCH.into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(RUST_STAGE_FILE);
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Refuse an empty URL, a missing checksum when one is required, a non-`.exe` name,
/// or any asset other than `halcyon-taskbar.exe`. Nothing is written.
pub fn validate_download(info: &UpdateInfo, require_checksum: bool) -> Result<(), String> {
    if info.setup_url.is_empty() {
        return Err(MSG_INVALID.into());
    }
    if require_checksum && info.sha256.as_deref().filter(|s| is_sha256_hex(s)).is_none() {
        return Err(MSG_NO_CHECKSUM.into());
    }
    let name = file_name_only(info.setup_name.trim());
    if name.is_empty() || !name.to_ascii_lowercase().ends_with(".exe") {
        return Err(MSG_INVALID.into());
    }
    if name.bytes().any(|b| b < 0x20 || matches!(b, b'<' | b'>' | b':' | b'"' | b'|' | b'?' | b'*')) {
        return Err(MSG_INVALID.into());
    }
    if stage_name(name).is_none() {
        return Err("refused asset".into());
    }
    Ok(())
}

pub fn stage_name(asset: &str) -> Option<&'static str> {
    if asset.eq_ignore_ascii_case("halcyon-taskbar.exe") {
        Some("halcyon-taskbar.exe")
    } else {
        None
    }
}

pub fn classify(current: &SemVer, info: Option<&UpdateInfo>, store: bool, rust_build: bool) -> UpdateStatus {
    if store {
        return UpdateStatus::Disabled;
    }
    let Some(info) = info else { return UpdateStatus::NotFound };
    // Same or older is up to date even when the asset is the C# exe (nothing to install).
    // A newer C# asset is not an update for this binary.
    if &info.version <= current {
        return UpdateStatus::UpToDate;
    }
    if rust_build && !info.compatible_with_rust_build() {
        return UpdateStatus::NoCompatibleAsset;
    }
    UpdateStatus::UpdateAvailable
}

fn pick_asset<'a>(assets: &'a [(String, String)], ver: &SemVer) -> Option<&'a (String, String)> {
    let wants = ["AudioTaskbar.exe".to_string(), format!("AudioTaskbar-{ver}.exe"), format!("AudioTaskbar-Setup-{ver}.exe")];
    for w in &wants {
        if let Some(hit) = assets.iter().find(|(n, _)| n.eq_ignore_ascii_case(w)) {
            return Some(hit);
        }
    }
    assets.iter().find(|(n, _)| {
        let l = n.to_ascii_lowercase();
        l.starts_with("audiotaskbar-setup-") && l.ends_with(".exe")
    })
}

fn invalid_sums(pkg_name: &str) -> UpdateCheckResult {
    UpdateCheckResult {
        status: UpdateStatus::Error,
        info: None,
        message: MSG_INVALID.to_string(),
        detail: format!("SHA256SUMS.txt has no line for {pkg_name} — refusing update"),
    }
}

fn conclude(current: &SemVer, ver: &SemVer, info: Option<UpdateInfo>, source: &str) -> UpdateCheckResult {
    let Some(info) = info else {
        return if ver > current {
            fail(UpdateStatus::NoAsset, format!("release v{ver} has no halcyon-taskbar.exe asset"))
        } else {
            UpdateCheckResult {
                status: UpdateStatus::UpToDate,
                info: None,
                message: message_up_to_date(current),
                detail: format!("latest=v{ver}"),
            }
        };
    };
    if &info.version <= current {
        return UpdateCheckResult {
            status: UpdateStatus::UpToDate,
            message: message_up_to_date(current),
            detail: format!("{source} latest=v{}", info.version),
            info: Some(info),
        };
    }
    if !info.compatible_with_rust_build() {
        return UpdateCheckResult {
            status: UpdateStatus::NoCompatibleAsset,
            message: MSG_NO_RELEASE.to_string(),
            detail: format!("{source} -> {} v{} refused (not halcyon-taskbar.exe)", info.setup_name, info.version),
            info: Some(info),
        };
    }
    let message = message_available(&info.version);
    let detail = format!("{source} -> {} v{}", info.setup_name, info.version);
    UpdateCheckResult { status: UpdateStatus::UpdateAvailable, info: Some(info), message, detail }
}

/// Pure GitHub "latest release" check. `sums_text` / `manifest_text` are the bodies of those
/// assets when the release lists them (a missing body is a failed fetch and falls back).
/// A newer `AudioTaskbar*` package is reported as `NoCompatibleAsset` and is never installed.
pub fn evaluate_github_release(current: &SemVer, release_json: &str, sums_text: Option<&str>, manifest_text: Option<&str>) -> UpdateCheckResult {
    let root: serde_json::Value = match serde_json::from_str(release_json) {
        Ok(v) => v,
        Err(e) => return fail(UpdateStatus::Error, format!("invalid release data: {e}")),
    };
    let tag = root.get("tag_name").and_then(|t| t.as_str());
    let Some(ver) = tag.and_then(SemVer::parse) else {
        return fail(UpdateStatus::Error, format!("release tag is not vX.Y.Z: {}", tag.unwrap_or("")));
    };
    let mut assets: Vec<(String, String)> = Vec::new();
    if let Some(arr) = root.get("assets").and_then(|a| a.as_array()) {
        for a in arr {
            let n = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
            let u = a.get("browser_download_url").and_then(|x| x.as_str()).unwrap_or("");
            if !n.is_empty() && !u.is_empty() {
                assets.push((n.to_string(), u.to_string()));
            }
        }
    }
    let notes = root.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string();
    let page = root.get("html_url").and_then(|h| h.as_str()).unwrap_or("").to_string();
    let has_manifest = assets.iter().any(|(n, _)| n.eq_ignore_ascii_case("latest.json"));
    let has_sums = assets.iter().any(|(n, _)| n.eq_ignore_ascii_case("SHA256SUMS.txt"));

    let manifest_pkg = if has_manifest {
        manifest_text.and_then(|text| match parse_manifest(text, None) {
            Ok(m) if m.version == ver && !m.setup_url.is_empty() => Some(m),
            _ => None,
        })
    } else {
        None
    };

    let rust_asset = assets.iter().find(|(n, _)| n.eq_ignore_ascii_case(RUST_ASSET_NAME));
    let mut chosen: Option<UpdateInfo> = None;
    if let Some(m) = &manifest_pkg {
        if m.compatible_with_rust_build() {
            chosen = Some(m.clone());
        }
    }
    if chosen.is_none() {
        if let Some((name, url)) = rust_asset {
            chosen = Some(UpdateInfo {
                version: ver.clone(),
                setup_url: url.clone(),
                setup_name: name.clone(),
                sha256: None,
                notes: notes.clone(),
                page_url: page.clone(),
            });
        }
    }
    if chosen.is_none() {
        if let Some(m) = manifest_pkg {
            chosen = Some(m);
        } else if let Some((name, url)) = pick_asset(&assets, &ver) {
            chosen = Some(UpdateInfo {
                version: ver.clone(),
                setup_url: url.clone(),
                setup_name: name.clone(),
                sha256: None,
                notes: notes.clone(),
                page_url: page.clone(),
            });
        }
    }
    if let Some(info) = chosen.as_mut() {
        info.version = ver.clone();
        info.notes = notes.clone();
        info.page_url = page.clone();
        if info.sha256.is_none() && has_sums {
            let name = info.setup_name.clone();
            match parse_sha256_sums(sums_text.unwrap_or(""), &name) {
                Some(h) => info.sha256 = Some(h),
                None => return invalid_sums(&name),
            }
        }
    }
    conclude(current, &ver, chosen, "github")
}

/// Static `updateFeedUrl` check. Relative download URLs are resolved against the feed.
pub fn evaluate_feed(current: &SemVer, manifest_json: &str, feed_url: &str) -> UpdateCheckResult {
    let info = match parse_manifest(manifest_json, Some(feed_url)) {
        Ok(info) => info,
        Err(e) => return fail(UpdateStatus::Error, format!("invalid release data: {e}")),
    };
    if info.setup_url.is_empty() {
        return fail(UpdateStatus::NoAsset, "latest.json has no downloadUrl");
    }
    let ver = info.version.clone();
    conclude(current, &ver, Some(info), "feed")
}

/// NSIS silent-upgrade arguments. `/D=` is appended only for a portable copy and is last.
pub fn build_installer_arguments(current_exe_dir: &str, installed_location: Option<&str>) -> String {
    let mut args = String::from("/S /UPDATED /NODESKTOP /NOSTARTMENU");
    let cur = normalize_install_path(current_exe_dir);
    let inst = installed_location.map(str::trim).filter(|s| !s.is_empty()).map(normalize_install_path);
    let portable = match &inst {
        None => true,
        Some(inst) => !inst.eq_ignore_ascii_case(&cur),
    };
    if portable {
        args.push_str(" /D=");
        args.push_str(&cur);
    }
    args
}

fn normalize_install_path(p: &str) -> String {
    let p = p.trim().trim_end_matches(['\\', '/']);
    let mut prefix = String::new();
    let rest = if let Some(rest) = p.strip_prefix("\\\\") {
        prefix.push_str("\\\\");
        rest
    } else if p.len() >= 2 && p.as_bytes().get(1) == Some(&b':') {
        prefix.push_str(&p[..2]);
        p[2..].trim_start_matches(['\\', '/'])
    } else {
        p
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in rest.split(['\\', '/']) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop();
            continue;
        }
        parts.push(seg);
    }
    if prefix.is_empty() {
        parts.join("\\")
    } else if prefix.starts_with('\\') {
        format!("{prefix}{}", parts.join("\\"))
    } else if parts.is_empty() {
        format!("{prefix}\\")
    } else {
        format!("{prefix}\\{}", parts.join("\\"))
    }
}

/// True when the parent of `exe_dir` contains a `.git` directory or file (a dev checkout).
pub fn is_dev_checkout(exe_dir: &Path) -> bool {
    let text = exe_dir.as_os_str().to_string_lossy();
    let trimmed = text.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return false;
    }
    let path = Path::new(trimmed);
    let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let Some(parent) = full.parent() else { return false };
    parent.join(".git").exists()
}

pub fn autostart_command(exe_path: &str) -> String {
    format!("\"{exe_path}\" --minimized")
}

pub fn can_write_next_to(exe_path: &Path) -> bool {
    let Some(dir) = exe_path.parent() else { return false };
    if dir.as_os_str().is_empty() {
        return false;
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let probe = dir.join(format!(".at-write-test-{}-{nanos}", std::process::id()));
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub fn cleanup_old_backup(exe_path: Option<&Path>) {
    let Some(exe) = exe_path else { return };
    let mut old = exe.as_os_str().to_owned();
    old.push(".old");
    if Path::new(&old).is_file() {
        let _ = std::fs::remove_file(old);
    }
}

fn cmd_quote(path: &str) -> String {
    path.replace('%', "%%")
}

fn push_line(s: &mut String, text: &str) {
    s.push_str(text);
    s.push_str("\r\n");
}

/// `apply-update.cmd`: wait until `pid` exits, swap the exe, roll back on failure, relaunch minimized.
pub fn build_apply_script(pid: u32, new_exe: &str, target_exe: &str, log_path: &str, relaunch: bool, wait_seconds: i32) -> String {
    let wait = wait_seconds.max(1);
    let mut s = String::new();
    push_line(&mut s, "@echo off");
    push_line(&mut s, "chcp 65001 >nul");
    push_line(&mut s, "setlocal");
    push_line(&mut s, &format!("set \"NEW={}\"", cmd_quote(new_exe)));
    push_line(&mut s, &format!("set \"TARGET={}\"", cmd_quote(target_exe)));
    push_line(&mut s, &format!("set \"LOG={}\"", cmd_quote(log_path)));
    push_line(&mut s, "set /a N=0");
    push_line(&mut s, ":wait");
    push_line(&mut s, &format!("tasklist /FI \"PID eq {pid}\" /NH 2>nul | find \" {pid} \" >nul"));
    push_line(&mut s, "if errorlevel 1 goto gone");
    push_line(&mut s, "set /a N+=1");
    push_line(&mut s, &format!("if %N% GEQ {wait} goto timeout"));
    push_line(&mut s, "ping -n 2 127.0.0.1 >nul");
    push_line(&mut s, "goto wait");
    push_line(&mut s, ":gone");
    push_line(&mut s, "if exist \"%TARGET%.old\" del /f /q \"%TARGET%.old\" >nul 2>&1");
    push_line(&mut s, "move /y \"%TARGET%\" \"%TARGET%.old\" >nul 2>&1");
    push_line(&mut s, "if errorlevel 1 goto fail");
    push_line(&mut s, "copy /y /b \"%NEW%\" \"%TARGET%\" >nul 2>&1");
    push_line(&mut s, "if errorlevel 1 goto rollback");
    push_line(&mut s, "echo %date% %time% apply-update: replaced \"%TARGET%\" >> \"%LOG%\"");
    push_line(&mut s, "del /f /q \"%NEW%\" >nul 2>&1");
    if relaunch {
        push_line(&mut s, "start \"\" \"%TARGET%\" --minimized --updated");
    }
    push_line(&mut s, "goto end");
    push_line(&mut s, ":rollback");
    push_line(&mut s, "move /y \"%TARGET%.old\" \"%TARGET%\" >nul 2>&1");
    push_line(&mut s, ":fail");
    push_line(&mut s, "echo %date% %time% apply-update: FAILED, kept the current version >> \"%LOG%\"");
    if relaunch {
        push_line(&mut s, "start \"\" \"%TARGET%\" --minimized");
    }
    push_line(&mut s, "goto end");
    push_line(&mut s, ":timeout");
    push_line(&mut s, "echo %date% %time% apply-update: app did not exit, update skipped >> \"%LOG%\"");
    push_line(&mut s, ":end");
    push_line(&mut s, "endlocal");
    push_line(&mut s, "(goto) 2>nul & del /f /q \"%~f0\"");
    s
}
