//! Dock, panel, config paths, and per-OS update offers. No window server.

use halcyon::layout::Rect;
use halcyon::platform::{
    self, autostart_file, choose_surface, config_file, lock_file, offer_update, place_bar, place_bars, reserved_edge,
    Edge, OsKind, PathEnv, SessionKind, SurfaceChoice, UpdateOffer, LINUX_ASSET, MACOS_ASSET, WINDOWS_ASSET,
    WINDOWS_SINGLETON,
};

fn env(home: &str) -> PathEnv {
    PathEnv {
        home: Some(home.into()),
        local_app_data: Some(r"C:\Users\hieu\AppData\Local".into()),
        xdg_config_home: None,
        xdg_runtime_dir: Some("/run/user/1000".into()),
    }
}

#[test]
fn dock_bottom_sits_just_above_the_reserved_strip() {
    let frame = Rect::new(0, 0, 1920, 1080);
    let visible = Rect::new(0, 0, 1920, 1032);
    assert_eq!(reserved_edge(frame, visible), Edge::Bottom);
    assert_eq!(place_bar(frame, visible, 48, false, Edge::Bottom), Rect::new(0, 984, 1920, 48));
}

#[test]
fn dock_left_right_and_top() {
    let frame = Rect::new(0, 0, 1920, 1080);
    let left = Rect::new(48, 0, 1872, 1080);
    assert_eq!(reserved_edge(frame, left), Edge::Left);
    assert_eq!(place_bar(frame, left, 48, false, Edge::Bottom), Rect::new(48, 0, 48, 1080));
    let right = Rect::new(0, 0, 1872, 1080);
    assert_eq!(reserved_edge(frame, right), Edge::Right);
    assert_eq!(place_bar(frame, right, 40, false, Edge::Bottom), Rect::new(1832, 0, 40, 1080));
    let top = Rect::new(0, 32, 1920, 1048);
    assert_eq!(reserved_edge(frame, top), Edge::Top);
    assert_eq!(place_bar(frame, top, 48, false, Edge::Bottom), Rect::new(0, 32, 1920, 48));
}

#[test]
fn autohide_uses_the_screen_edge_not_a_zero_inset() {
    let frame = Rect::new(0, 0, 1440, 900);
    let bar = place_bar(frame, frame, 48, true, Edge::Bottom);
    assert_eq!(bar, Rect::new(0, 852, 1440, 48));
    let side = place_bar(frame, frame, 48, true, Edge::Left);
    assert_eq!(side.x, 0);
    assert_eq!(side.w, 48);
}

#[test]
fn two_displays_each_get_a_bar() {
    let screens = [
        (Rect::new(0, 0, 1920, 1080), Rect::new(0, 0, 1920, 1032)),
        (Rect::new(1920, 0, 1280, 800), Rect::new(1920, 0, 1280, 752)),
    ];
    let bars = place_bars(&screens, 48, false, Edge::Bottom);
    assert_eq!(bars[0], Rect::new(0, 984, 1920, 48));
    assert_eq!(bars[1], Rect::new(1920, 704, 1280, 48));
}

#[test]
fn panel_workarea_matches_the_same_edge_rule() {
    let frame = Rect::new(0, 0, 1920, 1080);
    let work = Rect::new(0, 40, 1920, 1040);
    assert_eq!(reserved_edge(frame, work), Edge::Top);
    assert_eq!(place_bar(frame, work, 36, false, Edge::Bottom).y, 40);
}

#[test]
fn linux_surface_choice() {
    assert_eq!(choose_surface(SessionKind::X11, "GNOME", false), SurfaceChoice::X11Dock);
    assert_eq!(choose_surface(SessionKind::Wayland, "GNOME", false), SurfaceChoice::GnomeFallback);
    assert_eq!(choose_surface(SessionKind::Wayland, "ubuntu:GNOME", false), SurfaceChoice::GnomeFallback);
    assert_eq!(choose_surface(SessionKind::Wayland, "GNOME", true), SurfaceChoice::LayerShell);
    assert_eq!(choose_surface(SessionKind::Wayland, "sway", false), SurfaceChoice::LayerShell);
    assert_eq!(choose_surface(SessionKind::Wayland, "Hyprland", false), SurfaceChoice::LayerShell);
    assert_eq!(choose_surface(SessionKind::Wayland, "KDE", false), SurfaceChoice::LayerShell);
    assert_eq!(choose_surface(SessionKind::Wayland, "", false), SurfaceChoice::LayerShell);
}

#[test]
fn update_assets_never_cross_os() {
    assert_eq!(platform::asset_name(OsKind::Windows), WINDOWS_ASSET);
    assert_eq!(platform::asset_name(OsKind::Macos), MACOS_ASSET);
    assert_eq!(platform::asset_name(OsKind::Linux), LINUX_ASSET);
    assert_eq!(offer_update(OsKind::Windows, "halcyon-taskbar.exe"), UpdateOffer::InstallSelf);
    assert_eq!(offer_update(OsKind::Macos, "halcyon-taskbar.exe"), UpdateOffer::Refuse);
    assert_eq!(offer_update(OsKind::Linux, "halcyon-taskbar.exe"), UpdateOffer::Refuse);
    assert_eq!(offer_update(OsKind::Linux, "AudioTaskbar.exe"), UpdateOffer::Refuse);
    assert_eq!(offer_update(OsKind::Macos, "AudioTaskbar-Setup-5.6.0.exe"), UpdateOffer::Refuse);
    assert_eq!(offer_update(OsKind::Linux, LINUX_ASSET), UpdateOffer::NotifyPage);
    assert_eq!(offer_update(OsKind::Macos, MACOS_ASSET), UpdateOffer::NotifyPage);
    assert_eq!(offer_update(OsKind::Linux, MACOS_ASSET), UpdateOffer::Refuse);
    assert_eq!(offer_update(OsKind::Windows, LINUX_ASSET), UpdateOffer::Refuse);
    assert_eq!(WINDOWS_SINGLETON, r"Local\Hieunv1.AudioTaskbar.Singleton");
    assert_eq!(halcyon::safety::tap_events::SINGLETON, WINDOWS_SINGLETON);
}

#[test]
fn config_and_lock_paths() {
    let e = env("/home/hieu");
    assert_eq!(
        config_file(OsKind::Windows, &e),
        std::path::PathBuf::from(r"C:\Users\hieu\AppData\Local").join("AudioTaskbar").join("config.json")
    );
    assert_eq!(
        config_file(OsKind::Linux, &e),
        std::path::PathBuf::from("/home/hieu/.config/halcyon-taskbar/config.json")
    );
    let mut xdg = e.clone();
    xdg.xdg_config_home = Some("/cfg".into());
    assert_eq!(config_file(OsKind::Linux, &xdg), std::path::PathBuf::from("/cfg/halcyon-taskbar/config.json"));
    assert_eq!(lock_file(OsKind::Linux, &e), std::path::PathBuf::from("/run/user/1000/halcyon-taskbar.lock"));
    assert_eq!(
        config_file(OsKind::Macos, &e),
        std::path::PathBuf::from("/home/hieu/Library/Application Support/Halcyon Taskbar/config.json")
    );
    let desktop = autostart_file(OsKind::Linux, &xdg).unwrap();
    assert!(desktop.ends_with("autostart/halcyon-taskbar.desktop"));
    assert!(autostart_file(OsKind::Windows, &e).is_none());
    let plist = platform::macos_launch_agent("/App/halcyon-taskbar");
    assert!(plist.contains("com.hubertnguyen.halcyon-taskbar"));
    assert!(plist.contains("/App/halcyon-taskbar"));
    assert!(!plist.contains("HubertNguyen.AudioTaskbar"));
    let desktop_text = platform::linux_autostart_desktop("/usr/bin/halcyon-taskbar");
    assert!(desktop_text.contains("Exec=/usr/bin/halcyon-taskbar"));
    assert!(desktop_text.contains("[Desktop Entry]"));
}

#[test]
fn portal_rows_paint_into_a_reused_buffer() {
    let view = halcyon::portal_view::PortalView::open(halcyon::portal::Portal::open(halcyon::config::AppConfig::fresh()), 400, 96);
    let mut buf = vec![0u8; 200 * 120 * 4];
    halcyon::portal_view::paint_portal(&view, &mut buf, 200, 120);
    assert!(buf.iter().any(|b| *b != 0));
    let again = buf.clone();
    halcyon::portal_view::paint_portal(&view, &mut buf, 200, 120);
    assert_eq!(buf.len(), again.len());
}

#[cfg(unix)]
#[test]
fn second_lock_fails_until_the_first_drops() {
    let dir = std::env::temp_dir().join(format!("halcyon-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("halcyon-taskbar.lock");
    let first = platform::InstanceLock::acquire(&path).unwrap();
    assert!(platform::InstanceLock::acquire(&path).is_err());
    drop(first);
    let second = platform::InstanceLock::acquire(&path).unwrap();
    drop(second);
    let _ = std::fs::remove_dir_all(&dir);
}
