//! Per-OS placement, paths, and update offers. The math here has no windowing crate.
//! Windows keeps `%LOCALAPPDATA%\\AudioTaskbar` and the mutex name; this module
//! only describes that path. macOS and Linux hosts call the functions below.

use crate::config::AppConfig;
use crate::layout::Rect;
use crate::render::Diorama;
use crate::scene::{self, ComposeInput};
use crate::seasons::{self, SeasonCycler};
use crate::time::CivilTime;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static STOP: AtomicBool = AtomicBool::new(false);

pub fn request_stop() {
    STOP.store(true, Ordering::Relaxed);
}

pub fn stop_requested() -> bool {
    STOP.load(Ordering::Relaxed)
}

pub fn install_stop_signal() {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGINT, on_stop as *const () as usize);
        libc::signal(libc::SIGTERM, on_stop as *const () as usize);
    }
}

#[cfg(unix)]
unsafe extern "C" fn on_stop(_: i32) {
    request_stop();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsKind {
    Windows,
    Macos,
    Linux,
}

impl OsKind {
    pub fn current() -> Self {
        #[cfg(windows)]
        {
            OsKind::Windows
        }
        #[cfg(target_os = "macos")]
        {
            OsKind::Macos
        }
        #[cfg(target_os = "linux")]
        {
            OsKind::Linux
        }
        #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
        {
            OsKind::Linux
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionKind {
    X11,
    Wayland,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceChoice {
    /// `_NET_WM_WINDOW_TYPE_DOCK`, override-redirect, empty input shape.
    X11Dock,
    /// wlr-layer-shell (KDE, Sway, Hyprland, and any compositor that binds it).
    LayerShell,
    /// GNOME Wayland has no layer-shell. A normal transparent window, or a message.
    GnomeFallback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateOffer {
    /// Windows host may replace its own binary after a SHA-256 check.
    InstallSelf,
    /// macOS and Linux open the release page instead of swapping the running file.
    NotifyPage,
    Refuse,
}

/// The Windows singleton mutex. Unchanged from the C# app.
pub const WINDOWS_SINGLETON: &str = r"Local\Hieunv1.AudioTaskbar.Singleton";

pub const MACOS_ASSET: &str = "halcyon-taskbar-macos.tar.gz";
pub const LINUX_ASSET: &str = "halcyon-taskbar-linux.tar.gz";
pub const WINDOWS_ASSET: &str = "halcyon-taskbar.exe";

pub const LAUNCH_AGENT_LABEL: &str = "com.hubertnguyen.halcyon-taskbar";

pub fn asset_name(os: OsKind) -> &'static str {
    match os {
        OsKind::Windows => WINDOWS_ASSET,
        OsKind::Macos => MACOS_ASSET,
        OsKind::Linux => LINUX_ASSET,
    }
}

/// A Windows `.exe` is never an update on macOS or Linux. Those hosts only
/// notify and open the release page for their own archive.
pub fn offer_update(host: OsKind, asset: &str) -> UpdateOffer {
    let name = asset.rsplit(['/', '\\']).next().unwrap_or(asset);
    let lower = name.to_ascii_lowercase();
    if lower.contains("audiotaskbar") {
        return UpdateOffer::Refuse;
    }
    if lower.ends_with(".exe") && host != OsKind::Windows {
        return UpdateOffer::Refuse;
    }
    if lower == asset_name(host) {
        return if host == OsKind::Windows { UpdateOffer::InstallSelf } else { UpdateOffer::NotifyPage };
    }
    UpdateOffer::Refuse
}

/// Largest inset of `visible` inside `frame` is the reserved edge (Dock or panel).
pub fn reserved_edge(frame: Rect, visible: Rect) -> Edge {
    let left = (visible.x - frame.x).max(0);
    let top = (visible.y - frame.y).max(0);
    let right = (frame.right() - visible.right()).max(0);
    let bottom = (frame.bottom() - visible.bottom()).max(0);
    let mut best = Edge::Bottom;
    let mut n = bottom;
    if top > n {
        best = Edge::Top;
        n = top;
    }
    if left > n {
        best = Edge::Left;
        n = left;
    }
    if right > n {
        best = Edge::Right;
    }
    let _ = n;
    best
}

/// Bar sitting on the inner side of the reserved strip.
///
/// Coordinates are top-left, y grows downward, the same as the Windows layout rect.
/// When the Dock auto-hides, `visible` is the full frame and `edge` says where the
/// Dock will slide in from. The bar then sits on that edge of the frame.
pub fn place_bar(frame: Rect, visible: Rect, thickness: i32, autohide: bool, edge_when_hidden: Edge) -> Rect {
    let thickness = thickness.max(1);
    let edge = if autohide { edge_when_hidden } else { reserved_edge(frame, visible) };
    let area = if autohide { frame } else { visible };
    match edge {
        Edge::Bottom => Rect::new(area.x, area.bottom() - thickness, area.w.max(thickness), thickness),
        Edge::Top => Rect::new(area.x, area.y, area.w.max(thickness), thickness),
        Edge::Left => Rect::new(area.x, area.y, thickness, area.h.max(thickness)),
        Edge::Right => Rect::new(area.right() - thickness, area.y, thickness, area.h.max(thickness)),
    }
}

/// One bar per display. `screens` is `(frame, visible)`.
pub fn place_bars(screens: &[(Rect, Rect)], thickness: i32, autohide: bool, edge_when_hidden: Edge) -> Vec<Rect> {
    screens.iter().map(|(frame, visible)| place_bar(*frame, *visible, thickness, autohide, edge_when_hidden)).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathEnv {
    pub home: Option<String>,
    pub local_app_data: Option<String>,
    pub xdg_config_home: Option<String>,
    pub xdg_runtime_dir: Option<String>,
}

impl PathEnv {
    pub fn from_process() -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|s| !s.is_empty());
        Self {
            home: var("HOME"),
            local_app_data: var("LOCALAPPDATA"),
            xdg_config_home: var("XDG_CONFIG_HOME"),
            xdg_runtime_dir: var("XDG_RUNTIME_DIR"),
        }
    }
}

fn home_or_dot(env: &PathEnv) -> PathBuf {
    env.home.as_deref().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Config file for this OS. Windows matches `config::local_config_path`.
pub fn config_file(os: OsKind, env: &PathEnv) -> PathBuf {
    match os {
        OsKind::Windows => {
            let base = env.local_app_data.as_deref().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
            base.join("AudioTaskbar").join("config.json")
        }
        OsKind::Macos => home_or_dot(env).join("Library").join("Application Support").join("Halcyon Taskbar").join("config.json"),
        OsKind::Linux => {
            let base = env
                .xdg_config_home
                .as_deref()
                .map(PathBuf::from)
                .unwrap_or_else(|| home_or_dot(env).join(".config"));
            base.join("halcyon-taskbar").join("config.json")
        }
    }
}

pub fn lock_file(os: OsKind, env: &PathEnv) -> PathBuf {
    match os {
        OsKind::Windows => PathBuf::from(WINDOWS_SINGLETON),
        OsKind::Macos => home_or_dot(env).join("Library").join("Application Support").join("Halcyon Taskbar").join("instance.lock"),
        OsKind::Linux => {
            let base = env.xdg_runtime_dir.as_deref().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
            base.join("halcyon-taskbar.lock")
        }
    }
}

pub fn autostart_file(os: OsKind, env: &PathEnv) -> Option<PathBuf> {
    match os {
        OsKind::Windows => None,
        OsKind::Macos => Some(home_or_dot(env).join("Library").join("LaunchAgents").join(format!("{LAUNCH_AGENT_LABEL}.plist"))),
        OsKind::Linux => {
            let base = env
                .xdg_config_home
                .as_deref()
                .map(PathBuf::from)
                .unwrap_or_else(|| home_or_dot(env).join(".config"));
            Some(base.join("autostart").join("halcyon-taskbar.desktop"))
        }
    }
}

pub fn linux_autostart_desktop(exe: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName=Halcyon Taskbar\nComment=Halcyon Taskbar\nExec={exe}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

pub fn macos_launch_agent(exe: &str) -> String {
    let exe = xml_escape(exe);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{LAUNCH_AGENT_LABEL}</string>
<key>ProgramArguments</key><array><string>{exe}</string></array>
<key>RunAtLoad</key><true/>
<key>LimitLoadToSessionType</key><string>Aqua</string>
</dict></plist>
"#
    )
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn choose_surface(session: SessionKind, desktop: &str, layer_shell_available: bool) -> SurfaceChoice {
    match session {
        SessionKind::X11 => SurfaceChoice::X11Dock,
        SessionKind::Wayland => {
            let d = desktop.to_ascii_lowercase();
            if d.contains("gnome") && !layer_shell_available {
                SurfaceChoice::GnomeFallback
            } else {
                SurfaceChoice::LayerShell
            }
        }
    }
}

pub const GNOME_WAYLAND_MESSAGE: &str = "\
GNOME trên Wayland không có wlr-layer-shell, nên không neo được lên panel. \
Nếu DISPLAY trỏ tới XWayland, Halcyon mở cửa sổ trong suốt thường. \
Nếu không, hãy chạy trên X11, KDE, Sway hoặc Hyprland.";

/// Advisory lock. Drop closes the fd and releases the lock. The file stays
/// so the next process locks the same inode. Not used on Windows.
pub struct InstanceLock {
    file: Option<std::fs::File>,
}

impl InstanceLock {
    pub fn acquire(path: &Path) -> Result<Self, String> {
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
        }
        let file = std::fs::OpenOptions::new().read(true).write(true).create(true).open(path).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            let fd = std::os::fd::AsRawFd::as_raw_fd(&file);
            let rc = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
            if rc != 0 {
                return Err("Halcyon Taskbar is already running".into());
            }
        }
        let _ = file;
        Ok(Self { file: Some(file) })
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        if let Some(file) = self.file.take() {
            #[cfg(unix)]
            unsafe {
                libc::flock(std::os::fd::AsRawFd::as_raw_fd(&file), libc::LOCK_UN);
            }
            drop(file);
        }
    }
}

/// One diorama, one buffer. Pausing drops the static cache.
pub struct ScenePump {
    pub cfg: AppConfig,
    diorama: Diorama,
    cycler: SeasonCycler,
    started: Instant,
    paused: bool,
}

impl ScenePump {
    pub fn new(cfg: AppConfig) -> Self {
        Self { cfg, diorama: Diorama::new(), cycler: SeasonCycler::new(), started: Instant::now(), paused: false }
    }

    pub fn set_paused(&mut self, paused: bool) {
        if paused && !self.paused {
            self.diorama.release_static();
        }
        self.paused = paused;
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn frame(&mut self, width: u32, height: u32) -> &[u8] {
        if self.paused {
            return self.diorama.pixels();
        }
        let secs = self.started.elapsed().as_secs_f64();
        let local = CivilTime::from_unix_seconds(self.started.elapsed().as_secs_f64() + 1_700_000_000.0);
        let _ = secs;
        let season = self.cycler.current(local, &self.cfg.season, self.cfg.season_cycle_minutes, seasons::FALLBACK_LATITUDE);
        let preview = self.cfg.weather_preview.clone();
        let mood = scene::compose(ComposeInput {
            cfg: &self.cfg,
            local,
            hour_override: None,
            live: None,
            season,
            weather_preview: &preview,
        });
        let region = crate::regions::resolve(&self.cfg.region_mode, &self.cfg.weather_city, None, 0.0, 0.0, false);
        let bar = Rect::new(0, 0, width as i32, height as i32);
        self.diorama.render(&self.cfg, &mood, region.id, secs, width, height, &[], bar);
        self.diorama.pixels()
    }
}

/// Detect the Linux session from the environment. Empty means no display.
pub fn linux_session(wayland_display: Option<&str>, x11_display: Option<&str>, desktop: &str) -> Option<(SessionKind, SurfaceChoice)> {
    let wayland = wayland_display.map(|s| !s.is_empty()).unwrap_or(false);
    let x11 = x11_display.map(|s| !s.is_empty()).unwrap_or(false);
    if wayland {
        let choice = choose_surface(SessionKind::Wayland, desktop, false);
        return Some((SessionKind::Wayland, choice));
    }
    if x11 {
        return Some((SessionKind::X11, SurfaceChoice::X11Dock));
    }
    let _ = desktop;
    None
}
