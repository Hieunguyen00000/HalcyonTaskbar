//! Update policy compatible with the v5.5 feed. The Rust binary does not install
//! the published C# `AudioTaskbar.exe` over itself.

use sha2::{Digest, Sha256};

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

#[derive(Clone, Debug)]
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

pub fn parse_latest_json(text: &str) -> Result<UpdateInfo, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let ver_s = v.get("version").and_then(|x| x.as_str()).ok_or("version")?;
    let version = SemVer::parse(ver_s).ok_or("bad version")?;
    let name = v.get("fileName").or_else(|| v.get("name")).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let url = v.get("downloadUrl").or_else(|| v.get("url")).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let sha = v.get("sha256").and_then(|x| x.as_str()).map(|s| s.to_string());
    if let Some(sha) = &sha {
        if !is_sha256_hex(sha) {
            return Err("latest.json: invalid sha256.".into());
        }
    }
    let notes = v.get("notes").or_else(|| v.get("body")).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let page = v.get("pageUrl").or_else(|| v.get("html_url")).and_then(|x| x.as_str()).unwrap_or("").to_string();
    Ok(UpdateInfo {
        version,
        setup_url: url,
        setup_name: name,
        sha256: sha.map(|s| s.to_ascii_lowercase()),
        notes,
        page_url: page,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    UpToDate,
    UpdateAvailable,
    NotFound,
    NoCompatibleAsset,
    Disabled,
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
    let Some(expected) = info.sha256.as_deref() else {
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
pub fn commit_download(dir: &std::path::Path, asset_name: &str, bytes: &[u8], sha: &str) -> Result<std::path::PathBuf, String> {
    if stage_name(asset_name).is_none() {
        return Err("refused asset".into());
    }
    if !verify_sha256(bytes, sha) {
        return Err("checksum".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join("halcyon-taskbar.exe.download");
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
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
    if rust_build && !info.compatible_with_rust_build() {
        return UpdateStatus::NoCompatibleAsset;
    }
    if &info.version > current {
        UpdateStatus::UpdateAvailable
    } else {
        UpdateStatus::UpToDate
    }
}
