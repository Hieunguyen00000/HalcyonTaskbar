//! Append-only log for the desktop host. The C# TAP writes `app.log`; this
//! file is the Rust process's own trace so a crash on the next launch is
//! diagnosable without a debugger.

use std::io::Write;
use std::path::PathBuf;

pub fn path() -> PathBuf {
    let base = crate::config::local_config_path();
    base.parent().unwrap_or(std::path::Path::new(".")).join("halcyon-taskbar.log")
}

pub fn line(msg: &str) {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let text = format!("{stamp} {msg}\n");
    let path = path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(text.as_bytes());
    }
}
