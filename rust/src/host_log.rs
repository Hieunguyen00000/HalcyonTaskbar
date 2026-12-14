//! Append-only log for the desktop host. The C# TAP writes `app.log`; this
//! file is the Rust process's own trace so a crash on the next launch is
//! diagnosable without a debugger.

use std::io::Write;
use std::path::PathBuf;

pub fn path() -> PathBuf {
    let base = crate::config::local_config_path();
    base.parent().unwrap_or(std::path::Path::new(".")).join("halcyon-taskbar.log")
}

/// A broadcast (`WM_DISPLAYCHANGE`, session lock) can be delivered twice in one
/// tick. The second copy of the same line is dropped.
pub fn accept_repeat(previous: &str, next: &str, elapsed_ms: u128) -> bool {
    !(previous == next && elapsed_ms < 400)
}

pub fn line(msg: &str) {
    if !remember_line(msg) {
        return;
    }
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

fn remember_line(msg: &str) -> bool {
    use std::sync::Mutex;
    use std::time::Instant;
    static LAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if let Some((prev, at)) = last.as_ref() {
        if !accept_repeat(prev, msg, at.elapsed().as_millis()) {
            return false;
        }
    }
    *last = Some((msg.to_string(), now));
    true
}

#[cfg(test)]
mod tests {
    use super::accept_repeat;

    #[test]
    fn the_same_event_is_logged_once_inside_one_tick() {
        assert!(!accept_repeat("session lock", "session lock", 0));
        assert!(!accept_repeat("display or dpi change", "display or dpi change", 200));
        assert!(accept_repeat("session lock", "session unlock", 10));
        assert!(accept_repeat("session lock", "session lock", 400));
    }
}
