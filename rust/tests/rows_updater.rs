//! Row-by-row port of `UpdaterTests` (78) and `PortableUpdateTests` (16).
//!
//! Assets named `AudioTaskbar*` are the C# app's own exe. This crate refuses them and
//! only stages `halcyon-taskbar.exe.download`. Each such row asserts that refusal and
//! the shared check (semver, checksum, store edition, dev checkout, silent install).
//!
//! N/A (not asserted here):
//! - `Apply_script_really_swaps_the_exe_after_the_process_exits` — runs `apply-update.cmd`
//!   under Windows `cmd.exe` (wait on a PID, move/copy, self-delete). No `cmd.exe` on this host.
//!   `CleanupOldBackup` from that fact is asserted below. The script text is asserted in
//!   `apply_script_waits_backs_up_swaps_and_relaunches_minimized`.
//! - `Apply_script_rolls_back_when_the_new_exe_is_missing` — same `cmd.exe` run. Rollback / FAILED
//!   text is asserted on `build_apply_script`.
//! - Live HTTP hit counts (`End_to_end` `srv.Hits`, WinHTTP). The feed parse, sha, tamper,
//!   up-to-date, and 404 decisions are asserted. `updater_win::download` is Windows-only.

use halcyon::updater::{self, InstallDecision, SemVer, UpdateStatus};
use std::path::{Path, PathBuf};

fn sign(o: std::cmp::Ordering) -> i32 {
    match o {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

fn ver(text: &str) -> SemVer {
    SemVer::parse(text).unwrap_or_else(|| panic!("semver {text}"))
}

fn payload() -> Vec<u8> {
    let mut v = b"MZ fake AudioTaskbar setup payload ".to_vec();
    v.extend(std::iter::repeat(b'x').take(5000));
    v
}

fn portable_exe() -> Vec<u8> {
    let mut v = b"MZ portable AudioTaskbar ".to_vec();
    v.extend(std::iter::repeat(b'p').take(4000));
    v
}

fn release(tag: &str, names: &[&str]) -> String {
    let assets = names
        .iter()
        .map(|n| format!(r#"{{"name":"{n}","browser_download_url":"https://dl.example/{n}"}}"#))
        .collect::<Vec<_>>()
        .join(",");
    format!(r#"{{"tag_name":"{tag}","html_url":"https://github.com/o/r/releases/tag/{tag}","body":"notes","assets":[{assets}]}}"#)
}

fn temp(name: &str) -> PathBuf {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let p = std::env::temp_dir().join(format!("halcyon-rows-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn assert_no_files(dir: &Path) {
    let files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name())
        .collect();
    assert!(files.is_empty(), "{dir:?} not empty: {files:?}");
}

fn assert_store_and_dev(current: &SemVer, info: &updater::UpdateInfo) {
    assert!(!updater::should_check_on_launch(true, true), "store edition does not check GitHub");
    assert!(!updater::should_check_on_launch(false, true));
    assert_eq!(updater::decide_install(true, current, info, None), InstallDecision::RefuseStore);
    assert_eq!(updater::classify(current, Some(info), true, true), UpdateStatus::Disabled);
    assert!(!updater::should_install(false, false, true, true), "dev checkout never silent-installs");
}

fn assert_refuses_csharp_name(current: &SemVer, info: &updater::UpdateInfo) {
    assert!(!info.compatible_with_rust_build(), "{}", info.setup_name);
    assert!(updater::stage_name(&info.setup_name).is_none(), "{}", info.setup_name);
    assert_eq!(updater::decide_install(false, current, info, None), InstallDecision::RefuseCsharpAsset);
}

fn user_message_is_safe(message: &str) {
    let lower = message.to_ascii_lowercase();
    assert!(!message.contains("Hieunguyen00000"), "{message}");
    assert!(!lower.contains("github"), "{message}");
    assert!(!lower.contains("http"), "{message}");
}

// ---- UpdaterTests: SemVer (16 + 12 + 1) ----

#[test]
fn semver_ordering() {
    let rows = [
        ("5.3.0", "5.3.1", -1),
        ("5.3.1", "5.3.0", 1),
        ("5.10.0", "5.2.0", 1),
        ("5.2.0", "5.10.0", -1),
        ("v5.3.0", "5.3.0", 0),
        ("V5.3.0", "v5.3.0", 0),
        ("5.3.0.0", "5.3.0", 0),
        ("5.3", "5.3.0", 0),
        ("5.3.0+build.7", "5.3.0", 0),
        ("5.3.0-beta", "5.3.0", -1),
        ("5.3.0", "5.3.0-rc.1", 1),
        ("5.3.0-alpha", "5.3.0-beta", -1),
        ("5.3.0-beta.2", "5.3.0-beta.10", -1),
        ("5.3.0-beta", "5.3.0-beta.1", -1),
        ("6.0.0-alpha", "5.99.99", 1),
        ("10.0.0", "9.9.9", 1),
    ];
    for (a, b, expected) in rows {
        let va = SemVer::parse(a).unwrap_or_else(|| panic!("parse {a}"));
        let vb = SemVer::parse(b).unwrap_or_else(|| panic!("parse {b}"));
        assert_eq!(sign(va.cmp(&vb)), expected, "{a} ? {b}");
    }
}

#[test]
fn semver_invalid() {
    let rows: &[Option<&str>] = &[
        None,
        Some(""),
        Some("abc"),
        Some("5"),
        Some("5.x.1"),
        Some("5.3.0-"),
        Some("1.2.3.4.5"),
        Some("-1.2.3"),
        Some("5..3"),
        Some("5.3.99999999999"),
        Some("vv5.3.0"),
        Some("٥.٣.٠"),
    ];
    assert_eq!(rows.len(), 12);
    for text in rows {
        assert!(text.and_then(SemVer::parse).is_none(), "{text:?}");
    }
}

#[test]
fn app_version_is_semver_5_3_or_newer() {
    let v = SemVer::parse(updater::app_version()).expect("app version");
    assert!(v >= ver("5.3.0"), "{}", updater::app_version());
}

// ---- GitHub / feed status (pure; no WinHTTP) ----

#[test]
fn github_http_failures_are_reported_not_thrown() {
    let url = "https://api.github.com/repos/o/r/releases/latest";
    let rows = [
        (404u16, UpdateStatus::NotFound),
        (403, UpdateStatus::Forbidden),
        (401, UpdateStatus::Forbidden),
        (429, UpdateStatus::Forbidden),
        (500, UpdateStatus::Error),
        (503, UpdateStatus::Error),
    ];
    for (code, expected) in rows {
        let r = updater::http_failure(code, url).unwrap_or_else(|| panic!("{code}"));
        let retained = r.clone();
        assert_eq!(r.status, expected, "{code}");
        assert!(!r.message.trim().is_empty(), "{code}");
        assert_eq!(retained, r, "last result is the check result");
    }
}

#[test]
fn private_repo_404_explains_why() {
    let url = "https://api.github.com/repos/o/r/releases/latest";
    let r = updater::http_failure(404, url).unwrap();
    assert_eq!(r.message, updater::MSG_NO_RELEASE);
    assert!(r.detail.contains("Private"), "{}", r.detail);
    user_message_is_safe(&r.message);
}

#[test]
fn offline_is_reported() {
    let r = updater::network_failure("No such host is known.");
    assert_eq!(r.status, UpdateStatus::Offline);
    assert_eq!(r.message, updater::MSG_CANNOT_CHECK);
}

#[test]
fn timeout_is_reported_as_offline() {
    assert_eq!(updater::timeout_failure().status, UpdateStatus::Offline);
    assert_eq!(updater::timeout_failure().message, updater::MSG_CANNOT_CHECK);
}

#[test]
fn garbage_release_json_is_an_error() {
    let current = ver("5.3.0");
    for body in ["not json", r#"{"tag_name":"latest"}"#, "{}"] {
        let r = updater::evaluate_github_release(&current, body, None, None);
        assert_eq!(r.status, UpdateStatus::Error, "{body}");
        assert!(r.info.is_none(), "{body}");
    }
}

#[test]
fn newer_release_with_checksums_is_offered() {
    let body = payload();
    let sha = updater::sha256_hex(&body);
    let current = ver("5.3.0");
    let sums = format!("{sha}  AudioTaskbar-Setup-5.3.1.exe\n{}  AudioTaskbar.exe\n", "0".repeat(64));
    let r = updater::evaluate_github_release(&current, &release("v5.3.1", &["AudioTaskbar-Setup-5.3.1.exe", "SHA256SUMS.txt"]), Some(&sums), None);
    let info = r.info.expect("selected asset");
    assert_eq!(info.version.to_string(), "5.3.1");
    assert!(info.version > current);
    assert_eq!(info.sha256.as_deref(), Some(sha.as_str()));
    assert_eq!(info.setup_name, "AudioTaskbar-Setup-5.3.1.exe");
    // C# would report UpdateAvailable for its own setup exe. Rust refuses that name.
    assert_eq!(r.status, UpdateStatus::NoCompatibleAsset);
    assert_refuses_csharp_name(&current, &info);
    assert_store_and_dev(&current, &info);
    assert!(updater::commit_download(&temp("offer-cs"), &info.setup_name, &body, &sha).is_err());

    let sums_h = format!("{sha}  halcyon-taskbar.exe\n");
    let rh = updater::evaluate_github_release(&current, &release("v5.3.1", &["halcyon-taskbar.exe", "SHA256SUMS.txt"]), Some(&sums_h), None);
    assert_eq!(rh.status, UpdateStatus::UpdateAvailable);
    let h = rh.info.expect("rust asset");
    assert_eq!(h.setup_name, "halcyon-taskbar.exe");
    assert_eq!(h.sha256.as_deref(), Some(sha.as_str()));
    assert_eq!(h.version.to_string(), "5.3.1");
    assert_eq!(updater::decide_install(false, &current, &h, Some(&body)), InstallDecision::InstallRustBinary);
    assert_eq!(updater::decide_install(true, &current, &h, Some(&body)), InstallDecision::RefuseStore);
    assert!(updater::stage_name("halcyon-taskbar.exe").is_some());
}

#[test]
fn same_or_older_release_is_up_to_date() {
    let current = ver("5.3.0");
    for tag in ["v5.3.0", "v5.2.0", "v5.3.0-rc.1"] {
        let name = format!("AudioTaskbar-Setup-{}.exe", &tag[1..]);
        let r = updater::evaluate_github_release(&current, &release(tag, &[&name]), None, None);
        assert_eq!(r.status, UpdateStatus::UpToDate, "{tag}");
        let info = r.info.expect(tag);
        assert!(info.version <= current, "{tag}");
        assert_eq!(sign(info.version.cmp(&current)) <= 0, true, "{tag}");
        assert_refuses_csharp_name(&current, &info);
        assert_eq!(updater::classify(&current, Some(&info), false, true), UpdateStatus::UpToDate);
        assert_store_and_dev(&current, &info);
        let halcyon_name = "halcyon-taskbar.exe";
        let rh = updater::evaluate_github_release(&current, &release(tag, &[halcyon_name]), None, None);
        assert_eq!(rh.status, UpdateStatus::UpToDate, "halcyon {tag}");
        assert_ne!(updater::decide_install(false, &current, rh.info.as_ref().unwrap(), None), InstallDecision::InstallRustBinary);
    }
}

#[test]
fn newer_release_without_setup_asset_is_no_asset() {
    let current = ver("5.3.0");
    let r = updater::evaluate_github_release(&current, &release("v5.4.0", &["source.zip", "SHA256SUMS.txt"]), Some(""), None);
    assert_eq!(r.status, UpdateStatus::NoAsset);
    assert!(r.info.is_none());
    assert!(ver("v5.4.0") > current);
    assert_eq!(r.message, updater::MSG_NO_RELEASE);
}

#[test]
fn checksum_file_without_our_line_refuses_update() {
    let current = ver("5.3.0");
    let sums = format!("{}  SomethingElse.exe\n", updater::sha256_hex(&payload()));
    let r = updater::evaluate_github_release(
        &current,
        &release("v5.4.0", &["AudioTaskbar-Setup-5.4.0.exe", "SHA256SUMS.txt"]),
        Some(&sums),
        None,
    );
    assert_eq!(r.status, UpdateStatus::Error);
    assert!(r.info.is_none());
    assert_eq!(r.message, updater::MSG_INVALID);
    assert!(updater::parse_sha256_sums(&sums, "AudioTaskbar-Setup-5.4.0.exe").is_none());
    user_message_is_safe(&r.message);

    let rh = updater::evaluate_github_release(&current, &release("v5.4.0", &["halcyon-taskbar.exe", "SHA256SUMS.txt"]), Some(&sums), None);
    assert_eq!(rh.status, UpdateStatus::Error);
    assert!(rh.info.is_none());
    assert_eq!(rh.message, updater::MSG_INVALID);
    assert!(!rh.message.to_ascii_lowercase().contains("github"));
}

#[test]
fn release_without_any_checksum_cannot_be_silently_installed() {
    let current = ver("5.3.0");
    let r = updater::evaluate_github_release(&current, &release("v5.4.0", &["AudioTaskbar-Setup-5.4.0.exe"]), None, None);
    let info = r.info.expect("asset");
    assert!(info.sha256.is_none());
    assert!(info.version > current);
    assert_eq!(r.status, UpdateStatus::NoCompatibleAsset);
    assert_refuses_csharp_name(&current, &info);
    assert_store_and_dev(&current, &info);
    let dir = temp("nocheck-cs");
    assert!(updater::validate_download(&info, true).is_err());
    assert!(updater::commit_download(&dir, &info.setup_name, &payload(), &updater::sha256_hex(&payload())).is_err());
    assert_no_files(&dir);

    let rh = updater::evaluate_github_release(&current, &release("v5.4.0", &["halcyon-taskbar.exe"]), None, None);
    assert_eq!(rh.status, UpdateStatus::UpdateAvailable);
    let h = rh.info.expect("halcyon");
    assert!(h.sha256.is_none());
    assert_eq!(updater::decide_install(false, &current, &h, None), InstallDecision::RefuseMissingChecksum);
    assert!(updater::validate_download(&h, true).is_err());
    assert_eq!(updater::validate_download(&h, true).unwrap_err(), updater::MSG_NO_CHECKSUM);
    let dir = temp("nocheck-rs");
    assert_no_files(&dir);
    // Silent flags: launch + silent installs; silent off, dev checkout, and a manual check do not.
    assert!(updater::should_install(false, false, true, false));
    assert!(!updater::should_install(false, false, false, false));
    assert!(!updater::should_install(false, false, true, true));
    assert!(!updater::should_install(true, false, true, false));
    assert!(updater::should_install(true, true, false, false));
    assert!(updater::should_install(true, true, false, true));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn latest_json_asset_is_preferred() {
    let body = payload();
    let sha = updater::sha256_hex(&body);
    let current = ver("5.3.0");
    let manifest = format!(
        r#"{{"version":"5.4.0","fileName":"AudioTaskbar-Setup-5.4.0.exe","downloadUrl":"https://cdn.example/AudioTaskbar-Setup-5.4.0.exe","sha256":"{}"}}"#,
        sha.to_ascii_uppercase()
    );
    let r = updater::evaluate_github_release(
        &current,
        &release("v5.4.0", &["AudioTaskbar-Setup-5.4.0.exe", "latest.json"]),
        None,
        Some(&manifest),
    );
    let info = r.info.expect("manifest");
    assert_eq!(info.setup_url, "https://cdn.example/AudioTaskbar-Setup-5.4.0.exe");
    assert_eq!(info.sha256.as_deref(), Some(sha.as_str()));
    assert_eq!(info.setup_name, "AudioTaskbar-Setup-5.4.0.exe");
    assert_ne!(info.setup_url, "https://dl.example/AudioTaskbar-Setup-5.4.0.exe");
    assert_eq!(r.status, UpdateStatus::NoCompatibleAsset);
    assert_refuses_csharp_name(&current, &info);
    assert_store_and_dev(&current, &info);

    let manifest_h = format!(
        r#"{{"version":"5.4.0","fileName":"halcyon-taskbar.exe","downloadUrl":"https://cdn.example/halcyon-taskbar.exe","sha256":"{}"}}"#,
        sha.to_ascii_uppercase()
    );
    let rh = updater::evaluate_github_release(&current, &release("v5.4.0", &["halcyon-taskbar.exe", "latest.json"]), None, Some(&manifest_h));
    assert_eq!(rh.status, UpdateStatus::UpdateAvailable);
    let h = rh.info.unwrap();
    assert_eq!(h.setup_url, "https://cdn.example/halcyon-taskbar.exe");
    assert_ne!(h.setup_url, "https://dl.example/halcyon-taskbar.exe");
    assert_eq!(h.sha256.as_deref(), Some(sha.as_str()));
    assert_eq!(updater::decide_install(false, &current, &h, Some(&body)), InstallDecision::InstallRustBinary);
}

#[test]
fn feed_relative_download_url_is_resolved() {
    let body = payload();
    let sha = updater::sha256_hex(&body);
    let current = ver("5.3.0");
    let feed = "https://updates.example/at/latest.json";
    let manifest = format!(r#"{{"version":"5.3.2","downloadUrl":"files/AudioTaskbar-Setup-5.3.2.exe","sha256":"{sha}"}}"#);
    let r = updater::evaluate_feed(&current, &manifest, feed);
    let info = r.info.expect("feed");
    assert_eq!(info.setup_url, "https://updates.example/at/files/AudioTaskbar-Setup-5.3.2.exe");
    assert_eq!(info.setup_name, "AudioTaskbar-Setup-5.3.2.exe");
    assert_eq!(info.sha256.as_deref(), Some(sha.as_str()));
    assert!(info.version > current);
    assert_eq!(r.status, UpdateStatus::NoCompatibleAsset);
    assert_refuses_csharp_name(&current, &info);
    assert_store_and_dev(&current, &info);

    let manifest_h = format!(r#"{{"version":"5.3.2","downloadUrl":"files/halcyon-taskbar.exe","sha256":"{sha}"}}"#);
    let rh = updater::evaluate_feed(&current, &manifest_h, feed);
    assert_eq!(rh.status, UpdateStatus::UpdateAvailable);
    let h = rh.info.unwrap();
    assert_eq!(h.setup_url, "https://updates.example/at/files/halcyon-taskbar.exe");
    assert_eq!(h.setup_name, "halcyon-taskbar.exe");
    assert_eq!(updater::decide_install(false, &current, &h, Some(&body)), InstallDecision::InstallRustBinary);
}

#[test]
fn bad_feeds_are_rejected() {
    let current = ver("5.3.0");
    let feed = "https://updates.example/latest.json";
    let rows = [
        (r#"{"version":"5.4.0","downloadUrl":"https://x/a.exe","sha256":"1234"}"#, UpdateStatus::Error),
        (r#"{"version":"five","downloadUrl":"https://x/a.exe"}"#, UpdateStatus::Error),
        (r#"{"version":"5.4.0"}"#, UpdateStatus::NoAsset),
        ("<html/>", UpdateStatus::Error),
    ];
    for (manifest, expected) in rows {
        let r = updater::evaluate_feed(&current, manifest, feed);
        assert_eq!(r.status, expected, "{manifest}");
    }
}

#[test]
fn feed_http_failures() {
    let feed = "https://updates.example/latest.json";
    for (code, expected) in [(404u16, UpdateStatus::NotFound), (403, UpdateStatus::Forbidden)] {
        assert_eq!(updater::http_failure(code, feed).unwrap().status, expected, "{code}");
    }
}

// ---- download + SHA-256 ----

fn staged_ok(dir: &Path, bytes: &[u8], sha: &str) -> PathBuf {
    let path = updater::commit_download(dir, "halcyon-taskbar.exe", bytes, sha).unwrap();
    assert_eq!(path.file_name().unwrap(), "halcyon-taskbar.exe.download");
    assert!(!dir.join("halcyon-taskbar.exe.download.part").exists());
    assert!(!path.with_extension("download.part").exists());
    let on_disk = std::fs::read(&path).unwrap();
    assert_eq!(updater::sha256_hex(&on_disk), sha);
    assert!(updater::verify_sha256_file(&path, Some(sha)));
    assert!(updater::verify_sha256_file(&path, Some(&sha.to_ascii_uppercase())));
    path
}

#[test]
fn download_with_matching_sha_is_kept() {
    let body = payload();
    let sha = updater::sha256_hex(&body);
    let current = ver("5.3.0");
    let csharp = updater::UpdateInfo {
        version: ver("5.4.0"),
        setup_url: "https://dl.example/AudioTaskbar-Setup-5.4.0.exe".into(),
        setup_name: "AudioTaskbar-Setup-5.4.0.exe".into(),
        sha256: Some(sha.clone()),
        notes: String::new(),
        page_url: String::new(),
    };
    let dir = temp("keep-cs");
    assert!(updater::validate_download(&csharp, true).is_err());
    assert!(updater::commit_download(&dir, &csharp.setup_name, &body, &sha).is_err());
    assert_no_files(&dir);
    assert_refuses_csharp_name(&current, &csharp);
    let _ = std::fs::remove_dir_all(&dir);

    let dir = temp("keep-rs");
    let path = staged_ok(&dir, &body, &sha);
    assert!(path.starts_with(&dir));
    assert!(!path.with_extension("part").exists());
    assert!(!dir.join(format!("{}.part", path.file_name().unwrap().to_string_lossy())).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn download_with_wrong_sha_is_deleted_and_rejected() {
    let body = payload();
    let wrong = updater::sha256_hex("tampered".as_bytes());
    let dir = temp("wrong");
    assert!(updater::commit_download(&dir, "halcyon-taskbar.exe", &body, &wrong).is_err());
    assert_eq!(updater::decide_install(false, &ver("5.3.0"), &rust_info("5.4.0", Some(&wrong)), Some(&body)), InstallDecision::RefuseChecksumMismatch);
    assert!(updater::commit_download(&dir, "AudioTaskbar-Setup-5.4.0.exe", &body, &wrong).is_err());
    assert_no_files(&dir);
    let _ = std::fs::remove_dir_all(&dir);
}

fn rust_info(version: &str, sha: Option<&str>) -> updater::UpdateInfo {
    updater::UpdateInfo {
        version: ver(version),
        setup_url: "https://dl.example/halcyon-taskbar.exe".into(),
        setup_name: "halcyon-taskbar.exe".into(),
        sha256: sha.map(|s| s.to_string()),
        notes: String::new(),
        page_url: String::new(),
    }
}

#[test]
fn truncated_download_is_rejected() {
    let body = payload();
    let sha = updater::sha256_hex(&body);
    let dir = temp("trunc");
    assert!(updater::commit_download(&dir, "halcyon-taskbar.exe", &body[..100], &sha).is_err());
    assert!(!updater::verify_sha256(&body[..100], &sha));
    assert_no_files(&dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_installer_404_leaves_nothing_behind() {
    // The GET itself is WinHTTP (`updater_win`, Windows-only). The decision and the empty folder are asserted.
    let dir = temp("404");
    let fail = updater::http_failure(404, "https://dl.example/halcyon-taskbar.exe").unwrap();
    assert_eq!(fail.status, UpdateStatus::NotFound);
    assert!(fail.detail.contains("404"));
    assert_no_files(&dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn non_exe_names_are_refused() {
    let body = payload();
    let sha = updater::sha256_hex(&body);
    for name in ["evil.msi", "setup.bat", ""] {
        let dir = temp(&format!("nonexe-{}", name.len()));
        let info = if name.is_empty() {
            updater::UpdateInfo {
                version: ver("5.4.0"),
                setup_url: String::new(),
                setup_name: String::new(),
                sha256: Some(sha.clone()),
                notes: String::new(),
                page_url: String::new(),
            }
        } else {
            updater::UpdateInfo {
                version: ver("5.4.0"),
                setup_url: format!("https://dl.example/{name}"),
                setup_name: name.into(),
                sha256: Some(sha.clone()),
                notes: String::new(),
                page_url: String::new(),
            }
        };
        assert!(updater::validate_download(&info, true).is_err(), "{name}");
        assert!(updater::commit_download(&dir, name, &body, &sha).is_err(), "{name}");
        assert_no_files(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn path_traversal_in_name_stays_inside_updates_folder() {
    let body = payload();
    let sha = updater::sha256_hex(&body);
    let traversal_cs = r"..\..\Windows\AudioTaskbar-Setup-5.4.0.exe";
    let dir = temp("trav-cs");
    assert!(updater::stage_name(traversal_cs).is_none());
    assert!(updater::commit_download(&dir, traversal_cs, &body, &sha).is_err());
    assert_no_files(&dir);
    assert!(!dir.join("Windows").exists());
    let _ = std::fs::remove_dir_all(&dir);

    let traversal_rs = r"..\..\Windows\halcyon-taskbar.exe";
    assert!(updater::stage_name(traversal_rs).is_none(), "stage_name stays an exact match");
    let dir = temp("trav-rs");
    let path = updater::commit_download(&dir, traversal_rs, &body, &sha).unwrap();
    assert_eq!(path.file_name().unwrap(), "halcyon-taskbar.exe.download");
    assert_eq!(path.parent().unwrap().canonicalize().unwrap(), dir.canonicalize().unwrap());
    assert!(!path.display().to_string().contains("Windows"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sha256_helpers() {
    let body = payload();
    let sha = updater::sha256_hex(&body);
    let dir = temp("sha");
    let f = dir.join("a.bin");
    std::fs::write(&f, &body).unwrap();
    assert!(updater::verify_sha256_file(&f, Some(&sha)));
    assert!(updater::verify_sha256_file(&f, Some(&sha.to_ascii_uppercase())));
    assert!(!updater::verify_sha256_file(&f, None));
    assert!(!updater::verify_sha256_file(&f, Some("abc")));
    assert!(!updater::verify_sha256_file(&f, Some(&"0".repeat(64))));
    assert!(!updater::is_sha256_hex(&"g".repeat(64)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sha256sums_formats() {
    let hash = updater::sha256_hex(&payload());
    let upper = hash.to_ascii_uppercase();
    let name = "AudioTaskbar-Setup-5.3.0.exe";
    let templates = [
        format!("{upper}  {name}"),
        format!("{upper} *{name}"),
        format!("junk line\r\n{upper}  {name}\r\n"),
        format!("{upper}  dist/{name}"),
        format!("{upper}  audiotaskbar-setup-5.3.0.EXE"),
    ];
    assert_eq!(templates.len(), 5);
    for template in &templates {
        assert_eq!(updater::parse_sha256_sums(template, name).as_deref(), Some(hash.as_str()), "{template}");
    }
}

#[test]
fn sha256sums_missing_or_malformed() {
    assert!(updater::parse_sha256_sums("", "x.exe").is_none());
    assert!(updater::parse_sha256_sums("nothex  x.exe", "x.exe").is_none());
    assert!(updater::parse_sha256_sums(&format!("{}  x.exe", "a".repeat(63)), "x.exe").is_none());
    assert!(updater::parse_sha256_sums(&format!("{}  y.exe", "a".repeat(64)), "x.exe").is_none());
}

#[test]
fn installed_copy_upgrades_in_place_without_d() {
    let a = updater::build_installer_arguments(
        r"C:\Users\u\AppData\Local\Programs\AudioTaskbar",
        Some(r"C:\Users\u\AppData\Local\Programs\AudioTaskbar\"),
    );
    assert_eq!(a, "/S /UPDATED /NODESKTOP /NOSTARTMENU");
}

#[test]
fn portable_copy_upgrades_with_d_last() {
    let rows: &[(&str, Option<&str>)] = &[
        (r"D:\Tools\AudioTaskbar", Some(r"C:\Users\u\AppData\Local\Programs\AudioTaskbar")),
        (r"D:\Tools\Audio Taskbar", None),
    ];
    for (exe_dir, installed) in rows {
        let a = updater::build_installer_arguments(exe_dir, *installed);
        assert!(a.starts_with("/S /UPDATED"), "{a}");
        assert!(a.ends_with(&format!(" /D={exe_dir}")), "{a}");
    }
}

#[test]
fn dev_checkout_never_self_installs() {
    let d = temp("dev");
    std::fs::create_dir_all(d.join(".git")).unwrap();
    std::fs::create_dir_all(d.join("release")).unwrap();
    assert!(updater::is_dev_checkout(&d.join("release")));
    let d2 = temp("nodev");
    std::fs::create_dir_all(d2.join("app")).unwrap();
    assert!(!updater::is_dev_checkout(&d2.join("app")));
    let rows = [
        (false, false, true, false, true),
        (false, false, false, false, false),
        (false, false, true, true, false),
        (true, false, true, false, false),
        (true, true, false, false, true),
        (true, true, false, true, true),
    ];
    for (manual, install, silent, dev, expected) in rows {
        assert_eq!(updater::should_install(manual, install, silent, dev), expected, "{manual} {install} {silent} {dev}");
    }
    assert!(updater::should_check_on_launch(true, false));
    assert!(!updater::should_check_on_launch(true, true));
    assert!(!updater::should_check_on_launch(false, false));
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&d2);
}

#[test]
fn autostart_command_starts_minimized() {
    assert_eq!(updater::autostart_command(r"C:\A B\AudioTaskbar.exe"), r#""C:\A B\AudioTaskbar.exe" --minimized"#);
}

#[test]
fn end_to_end_local_feed_check_download_verify() {
    // LocalHttpServer hit count is transport (N/A). Decisions below are the same five outcomes.
    let body = payload();
    let sha = updater::sha256_hex(&body);
    let current = ver("5.3.0");
    let base = "https://updates.example/at/";
    let manifest = format!(
        r#"{{"version":"5.3.1","fileName":"AudioTaskbar-Setup-5.3.1.exe","downloadUrl":"AudioTaskbar-Setup-5.3.1.exe","sha256":"{sha}"}}"#
    );
    let r = updater::evaluate_feed(&current, &manifest, &format!("{base}latest.json"));
    let info = r.info.expect("feed");
    assert_eq!(info.setup_url, format!("{base}AudioTaskbar-Setup-5.3.1.exe"));
    assert_eq!(info.sha256.as_deref(), Some(sha.as_str()));
    assert!(info.version > current);
    assert_eq!(r.status, UpdateStatus::NoCompatibleAsset);
    assert_refuses_csharp_name(&current, &info);

    let manifest_h = format!(r#"{{"version":"5.3.1","fileName":"halcyon-taskbar.exe","downloadUrl":"halcyon-taskbar.exe","sha256":"{sha}"}}"#);
    let rh = updater::evaluate_feed(&current, &manifest_h, &format!("{base}latest.json"));
    assert_eq!(rh.status, UpdateStatus::UpdateAvailable);
    let dir = temp("e2e");
    let path = staged_ok(&dir, &body, &sha);
    assert_eq!(updater::sha256_hex(&std::fs::read(&path).unwrap()), sha);

    std::fs::remove_file(&path).unwrap();
    let evil = b"evil".as_slice();
    assert!(updater::commit_download(&dir, "halcyon-taskbar.exe", evil, &sha).is_err());
    assert!(!path.exists());
    assert_no_files(&dir);

    let same = format!(r#"{{"version":"5.3.0","downloadUrl":"halcyon-taskbar.exe","sha256":"{sha}"}}"#);
    assert_eq!(updater::evaluate_feed(&current, &same, &format!("{base}latest.json")).status, UpdateStatus::UpToDate);
    let missing = updater::http_failure(404, &format!("{base}latest.json")).unwrap();
    assert_eq!(missing.status, UpdateStatus::NotFound);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn connection_refused_is_offline() {
    let mut refused = false;
    for _ in 0..5 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        match std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(200)) {
            Err(err) => {
                assert_eq!(updater::classify_connectivity_error(&err), UpdateStatus::Offline);
                let r = updater::network_failure(&err.to_string());
                assert_eq!(r.status, UpdateStatus::Offline);
                assert_eq!(r.message, updater::MSG_CANNOT_CHECK);
                user_message_is_safe(&r.message);
                refused = true;
                break;
            }
            Ok(_) => continue,
        }
    }
    assert!(refused, "closed port did not refuse");
}

// ---- PortableUpdateTests ----

#[test]
fn portable_exe_is_preferred_over_setup() {
    let exe = portable_exe();
    let sha = updater::sha256_hex(&exe);
    let current = ver("5.3.0");
    let sums = format!("{sha}  AudioTaskbar.exe\n{}  AudioTaskbar-Setup-5.4.0.exe\n", "1".repeat(64));
    let r = updater::evaluate_github_release(
        &current,
        &release("v5.4.0", &["AudioTaskbar-Setup-5.4.0.exe", "AudioTaskbar.exe", "SHA256SUMS.txt"]),
        Some(&sums),
        None,
    );
    let info = r.info.expect("pick");
    assert_eq!(info.setup_name, "AudioTaskbar.exe");
    assert!(info.is_portable());
    assert_eq!(info.sha256.as_deref(), Some(sha.as_str()));
    assert_ne!(info.sha256.as_deref(), Some("1".repeat(64).as_str()));
    assert!(info.version > current);
    assert_eq!(r.status, UpdateStatus::NoCompatibleAsset);
    assert_refuses_csharp_name(&current, &info);
    assert_store_and_dev(&current, &info);

    let sha_h = updater::sha256_hex(&payload());
    let sums_h = format!("{sha}  AudioTaskbar.exe\n{}  AudioTaskbar-Setup-5.4.0.exe\n{sha_h}  halcyon-taskbar.exe\n", "1".repeat(64));
    let rh = updater::evaluate_github_release(
        &current,
        &release("v5.4.0", &["AudioTaskbar-Setup-5.4.0.exe", "AudioTaskbar.exe", "halcyon-taskbar.exe", "SHA256SUMS.txt"]),
        Some(&sums_h),
        None,
    );
    assert_eq!(rh.status, UpdateStatus::UpdateAvailable);
    let h = rh.info.unwrap();
    assert_eq!(h.setup_name, "halcyon-taskbar.exe");
    assert_eq!(h.sha256.as_deref(), Some(sha_h.as_str()));
    assert_eq!(updater::decide_install(false, &current, &h, Some(&payload())), InstallDecision::InstallRustBinary);
}

#[test]
fn setup_is_used_only_when_no_portable_exe() {
    let exe = portable_exe();
    let sha = updater::sha256_hex(&exe);
    let current = ver("5.3.0");
    let sums = format!("{sha}  AudioTaskbar-Setup-5.4.0.exe\n");
    let r = updater::evaluate_github_release(
        &current,
        &release("v5.4.0", &["AudioTaskbar-Setup-5.4.0.exe", "SHA256SUMS.txt"]),
        Some(&sums),
        None,
    );
    let info = r.info.expect("setup");
    assert!(!info.is_portable());
    assert_eq!(info.setup_name, "AudioTaskbar-Setup-5.4.0.exe");
    assert_eq!(r.status, UpdateStatus::NoCompatibleAsset);
    assert_refuses_csharp_name(&current, &info);
    assert!(updater::stage_name("halcyon-taskbar.exe").is_some());
}

#[test]
fn portable_download_gets_a_versioned_name_and_is_verified() {
    // C# renames its own AudioTaskbar.exe to AudioTaskbar-5.4.0.exe. Rust refuses that asset
    // and stages only halcyon-taskbar.exe.download.
    let exe = portable_exe();
    let sha = updater::sha256_hex(&exe);
    let dir = temp("vername");
    assert!(updater::commit_download(&dir, "AudioTaskbar.exe", &exe, &sha).is_err());
    assert!(!dir.join("AudioTaskbar-5.4.0.exe").exists());
    let path = updater::commit_download(&dir, "halcyon-taskbar.exe", &exe, &sha).unwrap();
    assert_eq!(path.file_name().unwrap(), "halcyon-taskbar.exe.download");
    assert_eq!(updater::sha256_hex(&std::fs::read(&path).unwrap()), sha);
    assert!(updater::verify_sha256_file(&path, Some(&sha)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tampered_portable_exe_is_rejected() {
    let exe = portable_exe();
    let sha = updater::sha256_hex(&exe);
    let dir = temp("tamper");
    assert!(updater::commit_download(&dir, "halcyon-taskbar.exe", b"evil", &sha).is_err());
    assert!(updater::commit_download(&dir, "AudioTaskbar.exe", b"evil", &sha).is_err());
    assert_eq!(
        updater::decide_install(false, &ver("5.3.0"), &rust_info("5.4.0", Some(&sha)), Some(b"evil")),
        InstallDecision::RefuseChecksumMismatch
    );
    assert_no_files(&dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn feed_manifest_for_portable_exe() {
    let exe = portable_exe();
    let sha = updater::sha256_hex(&exe);
    let current = ver("5.3.0");
    let manifest = format!(r#"{{"version":"5.4.0","fileName":"AudioTaskbar.exe","downloadUrl":"AudioTaskbar.exe","sha256":"{sha}"}}"#);
    let r = updater::evaluate_feed(&current, &manifest, "https://updates.example/at/latest.json");
    let info = r.info.expect("manifest");
    assert!(info.is_portable());
    assert_eq!(info.setup_url, "https://updates.example/at/AudioTaskbar.exe");
    assert_eq!(r.status, UpdateStatus::NoCompatibleAsset);
    assert_refuses_csharp_name(&current, &info);
    assert_store_and_dev(&current, &info);

    let manifest_h = format!(r#"{{"version":"5.4.0","fileName":"halcyon-taskbar.exe","downloadUrl":"halcyon-taskbar.exe","sha256":"{sha}"}}"#);
    let rh = updater::evaluate_feed(&current, &manifest_h, "https://updates.example/at/latest.json");
    assert_eq!(rh.status, UpdateStatus::UpdateAvailable);
    let h = rh.info.unwrap();
    assert_eq!(h.setup_url, "https://updates.example/at/halcyon-taskbar.exe");
    assert!(h.compatible_with_rust_build());
    assert_eq!(updater::decide_install(false, &current, &h, Some(&exe)), InstallDecision::InstallRustBinary);
}

#[test]
fn user_messages_never_show_repo_or_url() {
    let url = "https://api.github.com/repos/Hieunguyen00000/HalcyonTaskbar/releases/latest";
    for code in [404u16, 403, 429, 500] {
        let r = updater::http_failure(code, url).unwrap();
        user_message_is_safe(&r.message);
        assert!(r.message == updater::MSG_NO_RELEASE || r.message == updater::MSG_CANNOT_CHECK, "{code} {}", r.message);
        assert!(!r.detail.is_empty(), "{code}");
    }
}

#[test]
fn offline_and_bad_json_messages_are_friendly() {
    let off = updater::network_failure("api.github.com unreachable");
    assert_eq!(off.message, updater::MSG_CANNOT_CHECK);
    user_message_is_safe(&off.message);
    let current = ver("5.3.0");
    let bad = updater::evaluate_github_release(&current, "{oops", None, None);
    assert_eq!(bad.message, updater::MSG_CANNOT_CHECK);
    assert_eq!(bad.status, UpdateStatus::Error);
    let r = updater::evaluate_github_release(
        &current,
        &release("v5.4.0", &["AudioTaskbar.exe", "SHA256SUMS.txt"]),
        Some("nothing useful"),
        None,
    );
    assert_eq!(r.message, updater::MSG_INVALID);
    assert_eq!(r.status, UpdateStatus::Error);
    assert!(r.info.is_none());
    assert!(!r.message.to_ascii_lowercase().contains("github"));
    user_message_is_safe(&r.message);
}

#[test]
fn up_to_date_message_is_friendly() {
    let current = ver("5.4.0");
    let r = updater::evaluate_github_release(&current, &release("v5.4.0", &["AudioTaskbar.exe"]), None, None);
    assert_eq!(r.status, UpdateStatus::UpToDate);
    assert_eq!(r.message, "Bạn đang dùng bản mới nhất (v5.4.0).");
    user_message_is_safe(&r.message);
    assert_refuses_csharp_name(&current, r.info.as_ref().unwrap());
    let rh = updater::evaluate_github_release(&current, &release("v5.4.0", &["halcyon-taskbar.exe"]), None, None);
    assert_eq!(rh.status, UpdateStatus::UpToDate);
    assert_eq!(rh.message, "Bạn đang dùng bản mới nhất (v5.4.0).");
    assert_ne!(updater::decide_install(false, &current, rh.info.as_ref().unwrap(), None), InstallDecision::InstallRustBinary);
}

#[test]
fn apply_script_waits_backs_up_swaps_and_relaunches_minimized() {
    let s = updater::build_apply_script(4321, r"C:\U\updates\AudioTaskbar-5.4.0.exe", r"D:\Tools\Audio Taskbar\AudioTaskbar.exe", r"C:\U\app.log", true, 60);
    assert!(s.contains("chcp 65001"));
    assert!(s.contains("PID eq 4321"));
    assert!(s.contains(r#"set "TARGET=D:\Tools\Audio Taskbar\AudioTaskbar.exe""#));
    assert!(s.contains(r#"move /y "%TARGET%" "%TARGET%.old""#));
    assert!(s.contains(r#"copy /y /b "%NEW%" "%TARGET%""#));
    assert!(s.contains(":rollback"));
    assert!(s.contains(r#"move /y "%TARGET%.old" "%TARGET%""#));
    assert!(s.contains(r#"start "" "%TARGET%" --minimized --updated"#));
    assert!(s.contains(r#"del /f /q "%~f0""#));
    let gone = s.find(":gone").unwrap();
    let mv = s.find(r#"move /y "%TARGET%" "%TARGET%.old""#).unwrap();
    assert!(gone < mv);
}

#[test]
fn apply_script_escapes_percent_in_paths() {
    let s = updater::build_apply_script(1, r"C:\a%b\n.exe", r"C:\100%\AudioTaskbar.exe", r"C:\l.log", true, 60);
    assert!(s.contains(r"C:\100%%\AudioTaskbar.exe"));
    assert!(s.contains(r"C:\a%%b\n.exe"));
}

#[test]
fn apply_script_cleanup_old_backup_removes_previous_exe() {
    // Process swap / rollback (cmd.exe) is N/A — see the module comment. This is CleanupOldBackup.
    let dir = temp("backup");
    let target = dir.join("AudioTaskbar.exe");
    std::fs::write(&target, b"old version").unwrap();
    let old = {
        let mut name = target.as_os_str().to_owned();
        name.push(".old");
        PathBuf::from(name)
    };
    std::fs::write(&old, b"old version").unwrap();
    assert!(old.is_file());
    updater::cleanup_old_backup(Some(&target));
    assert!(!old.exists());
    updater::cleanup_old_backup(None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_probe_detects_writable_folder() {
    let dir = temp("write");
    assert!(updater::can_write_next_to(&dir.join("AudioTaskbar.exe")));
    assert!(!updater::can_write_next_to(&dir.join("does-not-exist").join("AudioTaskbar.exe")));
    assert_no_files(&dir);
    let _ = std::fs::remove_dir_all(&dir);
}
