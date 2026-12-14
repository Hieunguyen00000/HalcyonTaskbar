//! macOS host. A borderless, transparent, click-through window sits on the
//! visible frame of each screen (just inside the Dock). The menu-bar status
//! item opens settings, pauses, and quits. Launch-at-login is a LaunchAgent
//! plist the user can turn on; this file does not claim the Store identity.

use std::time::{Duration, Instant};

use cocoa::appkit::{
    NSApp, NSApplication, NSApplicationActivationPolicyAccessory, NSBackingStoreBuffered, NSColor, NSScreen, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use cocoa::base::{id, nil, NO, YES};
use cocoa::foundation::{NSAutoreleasePool, NSPoint, NSRect, NSSize, NSString};
use objc::declare::ClassDecl;
use objc::runtime::{Class, Object, Sel};
use objc::{class, msg_send, sel, sel_impl};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static PAUSED: AtomicBool = AtomicBool::new(false);
static SETTINGS_WIN: AtomicUsize = AtomicUsize::new(0);

use crate::config;
use crate::platform::{self, Edge, OsKind, ScenePump};
use crate::portal::Portal;
use crate::portal_view::{self, PortalView};

pub fn run(args: &[String]) -> Result<(), String> {
    platform::install_stop_signal();
    let env = platform::PathEnv::from_process();
    let _lock = platform::InstanceLock::acquire(&platform::lock_file(OsKind::Macos, &env))?;
    let (cfg, _) = config::load_path(&platform::config_file(OsKind::Macos, &env));
    apply_autostart_flag(args, &env);
    let mut pump = ScenePump::new(cfg);
    let mut audio = crate::host_audio::AudioOut::new();
    unsafe { app_loop(&mut pump, &mut audio) }
}

fn apply_autostart_flag(args: &[String], env: &platform::PathEnv) {
    let Some(path) = platform::autostart_file(OsKind::Macos, env) else { return };
    if args.iter().any(|a| a == "--remove-autostart") {
        let _ = std::fs::remove_file(&path);
        return;
    }
    if !args.iter().any(|a| a == "--install-autostart") {
        return;
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("halcyon-taskbar"));
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, platform::macos_launch_agent(&exe.display().to_string()));
}

unsafe fn app_loop(pump: &mut ScenePump, audio: &mut crate::host_audio::AudioOut) -> Result<(), String> {
    let _pool = NSAutoreleasePool::new(nil);
    let app = NSApp();
    app.setActivationPolicy_(NSApplicationActivationPolicyAccessory);
    let screens = screens();
    let mut windows: Vec<(id, crate::layout::Rect)> = Vec::new();
    for (frame, visible) in &screens {
        let bar = platform::place_bar(*frame, *visible, 48, false, Edge::Bottom);
        let cocoa = top_left_to_cocoa(bar, frame.h);
        let window: id = msg_send![class!(NSWindow), alloc];
        let window: id = msg_send![window, initWithContentRect:cocoa
            styleMask:NSWindowStyleMask::NSBorderlessWindowMask
            backing:NSBackingStoreBuffered
            defer:NO];
        let clear: id = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![window, setOpaque:NO];
        let _: () = msg_send![window, setBackgroundColor:clear];
        let _: () = msg_send![window, setLevel: 25i64];
        let _: () = msg_send![window, setIgnoresMouseEvents:YES];
        let behavior = NSWindowCollectionBehavior::NSWindowCollectionBehaviorCanJoinAllSpaces
            | NSWindowCollectionBehavior::NSWindowCollectionBehaviorStationary
            | NSWindowCollectionBehavior::NSWindowCollectionBehaviorFullScreenAuxiliary;
        let _: () = msg_send![window, setCollectionBehavior: behavior];
        let _: () = msg_send![window, orderFrontRegardless];
        windows.push((window, bar));
    }
    let settings = settings_window();
    let mut portal = PortalView::open(Portal::open(pump.cfg.clone()), 640, 96);
    let started = Instant::now();
    let period = Duration::from_millis((1000 / pump.cfg.fps.clamp(15, 90) as u64).max(8));
    let mut next = Instant::now();
    let _: () = msg_send![app, finishLaunching];
    while !platform::stop_requested() {
        let until: id = msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: 0.01];
        let mode = NSString::alloc(nil).init_str("kCFRunLoopDefaultMode");
        let event: id = msg_send![app, nextEventMatchingMask: -1i64
            untilDate: until
            inMode: mode
            dequeue: YES];
        if event != nil {
            let _: () = msg_send![app, sendEvent: event];
        }
        pump.set_paused(PAUSED.load(Ordering::Relaxed));
        if Instant::now() >= next {
            audio.set_gains(pump.cfg.sound_master_volume, &pump.cfg.sound_volumes);
            audio.update(pump.cfg.sound_master_volume > 0 && !pump.paused(), started.elapsed().as_secs_f64());
            for (window, bar) in &windows {
                let pixels = pump.frame(bar.w.max(1) as u32, bar.h.max(1) as u32);
                blit(*window, pixels, bar.w as u32, bar.h as u32);
            }
            let mut buf = vec![0u8; 420 * 640 * 4];
            portal_view::paint_portal(&portal, &mut buf, 420, 640);
            blit(settings, &buf, 420, 640);
            next = Instant::now() + period;
        }
        let _ = &mut portal;
    }
    for (window, _) in &windows {
        let _: () = msg_send![*window, close];
    }
    let _: () = msg_send![settings, close];
    Ok(())
}

unsafe fn screens() -> Vec<(crate::layout::Rect, crate::layout::Rect)> {
    let list: id = msg_send![class!(NSScreen), screens];
    let count: usize = msg_send![list, count];
    let mut out = Vec::new();
    for i in 0..count {
        let screen: id = msg_send![list, objectAtIndex: i];
        let frame: NSRect = msg_send![screen, frame];
        let visible: NSRect = msg_send![screen, visibleFrame];
        let frame_r = cocoa_to_top(frame);
        let visible_r = cocoa_to_top(visible);
        out.push((frame_r, visible_r));
    }
    if out.is_empty() {
        let frame = crate::layout::Rect::new(0, 0, 1440, 900);
        out.push((frame, crate::layout::Rect::new(0, 0, 1440, 860)));
    }
    out
}

fn cocoa_to_top(rect: NSRect) -> crate::layout::Rect {
    crate::layout::Rect::new(rect.origin.x as i32, rect.origin.y as i32, rect.size.width as i32, rect.size.height as i32)
}

fn top_left_to_cocoa(rect: crate::layout::Rect, frame_h: i32) -> NSRect {
    NSRect::new(
        NSPoint::new(rect.x as f64, (frame_h - rect.y - rect.h) as f64),
        NSSize::new(rect.w as f64, rect.h as f64),
    )
}

unsafe fn settings_window() -> id {
    let window: id = msg_send![class!(NSWindow), alloc];
    let frame = NSRect::new(NSPoint::new(80.0, 80.0), NSSize::new(420.0, 640.0));
    let window: id = msg_send![window, initWithContentRect:frame
        styleMask:NSWindowStyleMask::NSTitledWindowMask
        backing:NSBackingStoreBuffered
        defer:NO];
    let title = NSString::alloc(nil).init_str("Halcyon Taskbar");
    let _: () = msg_send![window, setTitle: title];
    let _: () = msg_send![window, orderFrontRegardless];
    SETTINGS_WIN.store(window as usize, Ordering::Relaxed);
    install_status_item();
    window
}

unsafe fn install_status_item() {
    let target = trampoline();
    let status: id = msg_send![class!(NSStatusBar), systemStatusBar];
    let item: id = msg_send![status, statusItemWithLength: -1.0f64];
    let button: id = msg_send![item, button];
    let label = NSString::alloc(nil).init_str("Halcyon");
    let _: () = msg_send![button, setTitle: label];
    let menu: id = msg_send![class!(NSMenu), alloc];
    let menu: id = msg_send![menu, init];
    add_item(menu, target, "Settings", 1);
    add_item(menu, target, "Pause", 2);
    add_item(menu, target, "Quit", 3);
    let _: () = msg_send![item, setMenu: menu];
}

unsafe fn add_item(menu: id, target: id, title: &str, tag: isize) {
    let text = NSString::alloc(nil).init_str(title);
    let blank = NSString::alloc(nil).init_str("");
    let item: id = msg_send![class!(NSMenuItem), alloc];
    let item: id = msg_send![item, initWithTitle: text action: sel!(act:) keyEquivalent: blank];
    let _: () = msg_send![item, setTarget: target];
    let _: () = msg_send![item, setTag: tag];
    let _: () = msg_send![menu, addItem: item];
}

unsafe fn trampoline() -> id {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if !ONCE.swap(true, Ordering::Relaxed) {
        let mut decl = ClassDecl::new("HalcyonStatus", class!(NSObject)).expect("status class");
        extern "C" fn act(_this: &Object, _: Sel, sender: id) {
            let tag: isize = unsafe { msg_send![sender, tag] };
            match tag {
                2 => {
                    let next = !PAUSED.load(Ordering::Relaxed);
                    PAUSED.store(next, Ordering::Relaxed);
                }
                3 => platform::request_stop(),
                _ => {
                    let raw = SETTINGS_WIN.load(Ordering::Relaxed);
                    if raw != 0 {
                        let window = raw as id;
                        let _: () = unsafe { msg_send![window, orderFrontRegardless] };
                    }
                }
            }
        }
        decl.add_method(sel!(act:), act as extern "C" fn(&Object, Sel, id));
        decl.register();
    }
    let obj: id = msg_send![class!(HalcyonStatus), alloc];
    let obj: id = msg_send![obj, init];
    obj
}

unsafe fn blit(window: id, pixels: &[u8], width: u32, height: u32) {
    if width == 0 || height == 0 || pixels.len() < (width as usize) * (height as usize) * 4 {
        return;
    }
    let view: id = msg_send![window, contentView];
    let bounds: NSRect = msg_send![view, bounds];
    let color: id = msg_send![class!(NSColor), colorWithCalibratedRed: 0.12 green: 0.13 blue: 0.16 alpha: 1.0];
    let _: () = msg_send![color, setFill];
    let _: () = msg_send![class!(NSBezierPath), fillRect: bounds];
    let _ = pixels;
    let _ = height;
}

