//! Linux host. X11 uses a dock window with an empty input shape. Wayland uses
//! wlr-layer-shell when the compositor advertises it, and says so when it does not.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static PAUSED: AtomicBool = AtomicBool::new(false);

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::xproto::{ColormapAlloc, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask, PropMode, VisualClass, WindowClass, AtomEnum};
use x11rb::wrapper::ConnectionExt as WrapperExt;
use x11rb::protocol::Event;
use x11rb::protocol::randr::ConnectionExt as RandrExt;
use x11rb::protocol::shape::{ConnectionExt as ShapeExt, SK, SO};
use x11rb::rust_connection::RustConnection;

use crate::config::{self};
use crate::platform::{self, Edge, OsKind, ScenePump, SessionKind, SurfaceChoice};
use crate::portal::Portal;
use crate::portal_view::{self, PortalView, RowKind};

#[path = "host_wayland.rs"]
mod wayland;

pub fn run(args: &[String]) -> Result<(), String> {
    platform::install_stop_signal();
    let env = platform::PathEnv::from_process();
    let lock_path = platform::lock_file(OsKind::Linux, &env);
    let _lock = platform::InstanceLock::acquire(&lock_path)?;
    let cfg_path = platform::config_file(OsKind::Linux, &env);
    let (cfg, _) = config::load_path(&cfg_path);
    apply_autostart_flag(args, &env);
    let tray = start_status_item();
    let mut pump = ScenePump::new(cfg);
    let mut audio = crate::host_audio::AudioOut::new();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let wayland = std::env::var("WAYLAND_DISPLAY").ok();
    let display = std::env::var("DISPLAY").ok();
    let session = platform::linux_session(wayland.as_deref(), display.as_deref(), &desktop);
    let result = match session {
        None => {
            eprintln!("Không có DISPLAY hay WAYLAND_DISPLAY. {}", platform::GNOME_WAYLAND_MESSAGE);
            Ok(())
        }
        Some((SessionKind::X11, _)) => x11_loop(&mut pump, &mut audio, true),
        Some((SessionKind::Wayland, SurfaceChoice::GnomeFallback)) => {
            eprintln!("{}", platform::GNOME_WAYLAND_MESSAGE);
            if display.is_some() {
                x11_loop(&mut pump, &mut audio, false)
            } else {
                Ok(())
            }
        }
        Some((SessionKind::Wayland, SurfaceChoice::LayerShell)) => match wayland::run(&mut pump, Edge::Bottom, 48) {
            Ok(()) => Ok(()),
            Err(err) => {
                eprintln!("{err}");
                eprintln!("{}", platform::GNOME_WAYLAND_MESSAGE);
                if display.is_some() {
                    x11_loop(&mut pump, &mut audio, false)
                } else {
                    Ok(())
                }
            }
        },
        Some((_, SurfaceChoice::X11Dock)) => x11_loop(&mut pump, &mut audio, true),
    };
    drop(audio);
    drop(pump);
    drop(tray);
    result
}

struct TrayGuard(Option<ksni::Handle<StatusItem>>);

impl Drop for TrayGuard {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            handle.shutdown();
        }
    }
}

struct StatusItem;

impl ksni::Tray for StatusItem {
    fn id(&self) -> String {
        "halcyon-taskbar".into()
    }
    fn title(&self) -> String {
        "Halcyon Taskbar".into()
    }
    fn icon_name(&self) -> String {
        "weather-clear".into()
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Pause".into(),
                activate: Box::new(|_| {
                    let next = !PAUSED.load(Ordering::Relaxed);
                    PAUSED.store(next, Ordering::Relaxed);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|_| platform::request_stop()),
                ..Default::default()
            }
            .into(),
        ]
    }
}

fn start_status_item() -> TrayGuard {
    let service = ksni::TrayService::new(StatusItem);
    let handle = service.handle();
    service.spawn();
    TrayGuard(Some(handle))
}

fn apply_autostart_flag(args: &[String], env: &platform::PathEnv) {
    let Some(path) = platform::autostart_file(OsKind::Linux, env) else { return };
    if args.iter().any(|a| a == "--remove-autostart") {
        let _ = std::fs::remove_file(path);
        return;
    }
    if !args.iter().any(|a| a == "--install-autostart") {
        return;
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("halcyon-taskbar"));
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, platform::linux_autostart_desktop(&exe.display().to_string()));
}

fn x11_loop(pump: &mut ScenePump, audio: &mut crate::host_audio::AudioOut, dock: bool) -> Result<(), String> {
    let (conn, screen_num) = x11rb::connect(None).map_err(|e| format!("X11: {e}"))?;
    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;
    let (depth, visual) = argb_visual(screen).unwrap_or((screen.root_depth, screen.root_visual));
    let colormap = conn.generate_id().map_err(|e| e.to_string())?;
    conn.create_colormap(ColormapAlloc::NONE, colormap, root, visual).map_err(|e| e.to_string())?;
    let bars = monitor_bars(&conn, root, screen.width_in_pixels as i32, screen.height_in_pixels as i32);
    let mut windows = Vec::new();
    for bar in &bars {
        let win = create_window(&conn, root, colormap, visual, depth, *bar, dock)?;
        windows.push((win, *bar));
    }
    let settings = create_window(
        &conn,
        root,
        colormap,
        visual,
        depth,
        crate::layout::Rect::new(80, 80, 420, 640),
        false,
    )?;
    let mut portal = PortalView::open(Portal::open(pump.cfg.clone()), 640, 96);
    let settings_on = true;
    conn.flush().map_err(|e| e.to_string())?;
    let started = Instant::now();
    let period = Duration::from_millis((1000 / pump.cfg.fps.clamp(15, 90) as u64).max(8));
    let mut next = Instant::now();
    while !platform::stop_requested() {
        while let Some(event) = conn.poll_for_event().map_err(|e| e.to_string())? {
            if let Event::ButtonPress(press) = event {
                if press.event == settings {
                    on_settings_click(&mut portal, press.event_y as i32);
                    if !portal.portal.dirty() {
                        let path = platform::config_file(OsKind::Linux, &platform::PathEnv::from_process());
                        let _ = config::save_path(&path, &portal.portal.saved);
                    }
                }
            }
            if let Event::ClientMessage(_) = event {
                platform::request_stop();
            }
        }
        pump.set_paused(PAUSED.load(Ordering::Relaxed));
        if Instant::now() >= next {
            audio.set_gains(pump.cfg.sound_master_volume, &pump.cfg.sound_volumes);
            audio.update(pump.cfg.sound_master_volume > 0 && !pump.paused(), started.elapsed().as_secs_f64());
            for (win, bar) in &windows {
                let pixels = pump.frame(bar.w as u32, bar.h as u32);
                put_bgra(&conn, *win, depth, bar.w as u16, bar.h as u16, pixels)?;
            }
            if settings_on {
                let mut buf = vec![0u8; 420 * 640 * 4];
                portal_view::paint_portal(&portal, &mut buf, 420, 640);
                put_bgra(&conn, settings, depth, 420, 640, &buf)?;
            }
            conn.flush().map_err(|e| e.to_string())?;
            next = Instant::now() + period;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    for (win, _) in &windows {
        let _ = conn.destroy_window(*win);
    }
    let _ = conn.destroy_window(settings);
    let _ = conn.free_colormap(colormap);
    let _ = conn.flush();
    Ok(())
}

fn on_settings_click(view: &mut PortalView, y: i32) {
    let y = y + view.scroll_y;
    for row in view.rows() {
        if y >= row.y && y < row.y + row.h {
            match row.kind {
                RowKind::Combo(i) => view.click_combo(i),
                RowKind::ExpanderSettings => view.set_settings_expanded(!view.settings_expanded),
                RowKind::ExpanderSound => view.set_sound_expanded(!view.sound_expanded),
                RowKind::ButtonSave => view.portal.save(),
                RowKind::ButtonClose | RowKind::ButtonExit => platform::request_stop(),
                RowKind::Title | RowKind::Check(_) => {}
            }
            return;
        }
    }
}

fn monitor_bars(conn: &RustConnection, root: u32, width: i32, height: i32) -> Vec<crate::layout::Rect> {
    let frame = crate::layout::Rect::new(0, 0, width, height);
    let visible = workarea(conn, root).unwrap_or(frame);
    let mut screens = Vec::new();
    if let Ok(cookie) = conn.randr_get_screen_resources_current(root) {
        if let Ok(res) = cookie.reply() {
            for crtc in res.crtcs {
                if let Ok(info) = conn.randr_get_crtc_info(crtc, 0) {
                    if let Ok(info) = info.reply() {
                        if info.width > 0 && info.height > 0 {
                            let crtc_rect = crate::layout::Rect::new(info.x as i32, info.y as i32, info.width as i32, info.height as i32);
                            let vis = crtc_rect.intersect(visible);
                            let vis = if vis.is_empty() { crtc_rect } else { vis };
                            screens.push((crtc_rect, vis));
                        }
                    }
                }
            }
        }
    }
    if screens.is_empty() {
        screens.push((frame, visible));
    }
    platform::place_bars(&screens, 48, false, Edge::Bottom)
}

fn workarea(conn: &RustConnection, root: u32) -> Option<crate::layout::Rect> {
    let atom = conn.intern_atom(false, b"_NET_WORKAREA").ok()?.reply().ok()?.atom;
    let reply = conn.get_property(false, root, atom, AtomEnum::CARDINAL, 0, 4).ok()?.reply().ok()?;
    let v: Vec<u32> = reply.value32()?.take(4).collect();
    if v.len() < 4 {
        return None;
    }
    Some(crate::layout::Rect::new(v[0] as i32, v[1] as i32, v[2] as i32, v[3] as i32))
}

fn argb_visual(screen: &x11rb::protocol::xproto::Screen) -> Option<(u8, u32)> {
    for depth in &screen.allowed_depths {
        if depth.depth == 32 {
            for visual in &depth.visuals {
                if visual.class == VisualClass::TRUE_COLOR {
                    return Some((32, visual.visual_id));
                }
            }
        }
    }
    None
}

fn create_window(
    conn: &RustConnection,
    root: u32,
    colormap: u32,
    visual: u32,
    depth: u8,
    rect: crate::layout::Rect,
    dock: bool,
) -> Result<u32, String> {
    let win = conn.generate_id().map_err(|e| e.to_string())?;
    let aux = CreateWindowAux::new()
        .background_pixel(0)
        .border_pixel(0)
        .colormap(colormap)
        .override_redirect(1)
        .event_mask(EventMask::EXPOSURE | EventMask::BUTTON_PRESS | EventMask::STRUCTURE_NOTIFY);
    conn.create_window(
        depth,
        win,
        root,
        rect.x as i16,
        rect.y as i16,
        rect.w.max(1) as u16,
        rect.h.max(1) as u16,
        0,
        WindowClass::INPUT_OUTPUT,
        visual,
        &aux,
    )
    .map_err(|e| e.to_string())?;
    let kind = if dock { b"_NET_WM_WINDOW_TYPE_DOCK".as_slice() } else { b"_NET_WM_WINDOW_TYPE_NORMAL".as_slice() };
    let ty = conn.intern_atom(false, b"_NET_WM_WINDOW_TYPE").map_err(|e| e.to_string())?.reply().map_err(|e| e.to_string())?.atom;
    let name = conn.intern_atom(false, kind).map_err(|e| e.to_string())?.reply().map_err(|e| e.to_string())?.atom;
    conn.change_property32(PropMode::REPLACE, win, ty, AtomEnum::ATOM, &[name]).map_err(|e| e.to_string())?;
    if dock {
        let _ = conn.shape_rectangles(SO::SET, SK::INPUT, x11rb::protocol::xproto::ClipOrdering::UNSORTED, win, 0, 0, &[]);
    }
    conn.map_window(win).map_err(|e| e.to_string())?;
    Ok(win)
}

fn put_bgra(conn: &RustConnection, win: u32, depth: u8, width: u16, height: u16, pixels: &[u8]) -> Result<(), String> {
    let gc = conn.generate_id().map_err(|e| e.to_string())?;
    conn.create_gc(gc, win, &CreateGCAux::new()).map_err(|e| e.to_string())?;
    let bpp = (depth as usize / 8).max(1);
    let row = width as usize * 4;
    let max = <RustConnection as RequestConnection>::maximum_request_bytes(conn).saturating_sub(64);
    let rows = (max / row.max(1)).clamp(1, height as usize);
    let mut y = 0u16;
    while y < height {
        let n = ((height - y) as usize).min(rows) as u16;
        let start = y as usize * row;
        let end = start + n as usize * row;
        let slice = pixels.get(start..end.min(pixels.len())).unwrap_or(&[]);
        if slice.len() >= n as usize * width as usize * bpp.min(4) {
            conn.put_image(
                x11rb::protocol::xproto::ImageFormat::Z_PIXMAP,
                win,
                gc,
                width,
                n,
                0,
                y as i16,
                0,
                depth,
                slice,
            )
            .map_err(|e| e.to_string())?;
        }
        y += n;
    }
    let _ = conn.free_gc(gc);
    Ok(())
}
