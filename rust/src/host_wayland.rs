//! A small wlr-layer-shell client. No generated protocol crate: those pull a
//! toolchain this tree still builds with Cargo 1.83. The socket, shm buffer,
//! and layer surface are closed in `Drop`.

use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use crate::platform::{self, Edge, ScenePump};

pub struct LayerHost {
    stream: UnixStream,
    map: *mut u8,
    map_len: usize,
    memfd: i32,
    surface: u32,
    layer: u32,
    pool: u32,
    buffer: u32,
    shm: u32,
    width: i32,
    height: i32,
}

pub fn run(pump: &mut ScenePump, edge: Edge, thickness: i32) -> Result<(), String> {
    let mut host = LayerHost::connect()?;
    host.configure(edge, thickness)?;
    let period = std::time::Duration::from_millis((1000 / pump.cfg.fps.clamp(15, 90) as u64).max(8));
    loop {
        if platform::stop_requested() {
            break;
        }
        pump.set_paused(super::PAUSED.load(std::sync::atomic::Ordering::Relaxed));
        let pixels = pump.frame(host.width as u32, host.height as u32);
        host.blit(pixels)?;
        host.pump_events()?;
        std::thread::sleep(period);
    }
    Ok(())
}

impl LayerHost {
    fn connect() -> Result<Self, String> {
        let runtime = std::env::var("XDG_RUNTIME_DIR").map_err(|_| "XDG_RUNTIME_DIR is unset".to_string())?;
        let name = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
        let path = PathBuf::from(runtime).join(name);
        let stream = UnixStream::connect(&path).map_err(|e| format!("wayland connect: {e}"))?;
        stream.set_read_timeout(Some(Duration::from_millis(200))).ok();
        let mut host = Self {
            stream,
            map: std::ptr::null_mut(),
            map_len: 0,
            memfd: -1,
            surface: 0,
            layer: 0,
            pool: 0,
            buffer: 0,
            shm: 0,
            width: 960,
            height: 48,
        };
        let registry = host.alloc();
        host.send(1, 1, &registry.to_ne_bytes());
        let callback = host.alloc();
        host.send(1, 0, &callback.to_ne_bytes());
        let mut globals = Vec::new();
        host.roundtrip(callback, &mut globals)?;
        let find = |iface: &str| globals.iter().find(|g| g.interface == iface).cloned();
        let compositor = find("wl_compositor").ok_or_else(|| "wl_compositor missing".to_string())?;
        let shm = find("wl_shm").ok_or_else(|| "wl_shm missing".to_string())?;
        let shell = find("zwlr_layer_shell_v1").ok_or_else(|| "zwlr_layer_shell_v1 missing (GNOME Wayland has no layer-shell)".to_string())?;
        let comp_id = host.bind(&compositor);
        let shm_id = host.bind(&shm);
        host.shm = shm_id;
        let shell_id = host.bind(&shell);
        host.surface = host.alloc();
        host.send(comp_id, 0, &host.surface.to_ne_bytes());
        let region = host.alloc();
        host.send(comp_id, 1, &region.to_ne_bytes());
        // Empty region: the window does not take clicks.
        host.send(host.surface, 5, &region.to_ne_bytes());
        host.layer = host.alloc();
        let mut args = Vec::new();
        args.extend_from_slice(&host.layer.to_ne_bytes());
        args.extend_from_slice(&host.surface.to_ne_bytes());
        args.extend_from_slice(&0u32.to_ne_bytes());
        args.extend_from_slice(&2u32.to_ne_bytes()); // top layer
        put_string(&mut args, "halcyon-taskbar");
        host.send(shell_id, 0, &args);
        host.ensure_buffer(shm_id)?;
        let _ = comp_id;
        Ok(host)
    }

    fn configure(&mut self, edge: Edge, thickness: i32) -> Result<(), String> {
        let thickness = thickness.clamp(16, 128) as u32;
        self.height = thickness as i32;
        self.width = 64;
        let anchor: u32 = match edge {
            Edge::Bottom => 2 | 4 | 8,
            Edge::Top => 1 | 4 | 8,
            Edge::Left => 4 | 1 | 2,
            Edge::Right => 8 | 1 | 2,
        };
        let (set_w, set_h) = match edge {
            Edge::Left | Edge::Right => (thickness, 0),
            Edge::Top | Edge::Bottom => (0, thickness),
        };
        self.send(self.layer, 0, &u32_pair(set_w, set_h));
        self.send(self.layer, 1, &anchor.to_ne_bytes());
        let zone = thickness as i32;
        self.send(self.layer, 2, &zone.to_ne_bytes());
        self.send(self.layer, 3, &[0u8; 16]);
        self.send(self.layer, 4, &0u32.to_ne_bytes());
        self.send(self.surface, 6, &[]);
        self.read_configure()?;
        Ok(())
    }

    fn blit(&mut self, pixels: &[u8]) -> Result<(), String> {
        let bytes = (self.width.max(1) as usize).saturating_mul(self.height.max(1) as usize).saturating_mul(4);
        if self.map.is_null() || bytes != self.map_len {
            self.ensure_buffer(self.shm)?;
        }
        let dst = unsafe { std::slice::from_raw_parts_mut(self.map, bytes.min(self.map_len)) };
        let n = bytes.min(pixels.len()).min(dst.len());
        dst[..n].copy_from_slice(&pixels[..n]);
        let mut attach = Vec::new();
        attach.extend_from_slice(&self.buffer.to_ne_bytes());
        attach.extend_from_slice(&0i32.to_ne_bytes());
        attach.extend_from_slice(&0i32.to_ne_bytes());
        self.send(self.surface, 1, &attach);
        let mut damage = Vec::new();
        damage.extend_from_slice(&0i32.to_ne_bytes());
        damage.extend_from_slice(&0i32.to_ne_bytes());
        damage.extend_from_slice(&self.width.to_ne_bytes());
        damage.extend_from_slice(&self.height.to_ne_bytes());
        self.send(self.surface, 2, &damage);
        self.send(self.surface, 6, &[]);
        self.stream.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn ensure_buffer(&mut self, shm: u32) -> Result<(), String> {
        let bytes = (self.width.max(1) as usize) * (self.height.max(1) as usize) * 4;
        if self.memfd >= 0 {
            unsafe {
                libc::munmap(self.map as *mut libc::c_void, self.map_len);
                libc::close(self.memfd);
            }
            self.memfd = -1;
            self.map = std::ptr::null_mut();
        }
        let fd = unsafe { libc::memfd_create(b"halcyon\0".as_ptr() as *const libc::c_char, 0) };
        if fd < 0 {
            return Err("memfd_create failed".into());
        }
        if unsafe { libc::ftruncate(fd, bytes as libc::off_t) } != 0 {
            unsafe { libc::close(fd) };
            return Err("ftruncate failed".into());
        }
        let map = unsafe { libc::mmap(std::ptr::null_mut(), bytes, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        if map == libc::MAP_FAILED {
            unsafe { libc::close(fd) };
            return Err("mmap failed".into());
        }
        self.memfd = fd;
        self.map = map as *mut u8;
        self.map_len = bytes;
        let pool = self.alloc();
        let mut args = Vec::new();
        args.extend_from_slice(&pool.to_ne_bytes());
        args.extend_from_slice(&(bytes as i32).to_ne_bytes());
        self.send_fd(shm, 0, &args, fd)?;
        self.pool = pool;
        self.buffer = self.alloc();
        let mut buf = Vec::new();
        buf.extend_from_slice(&self.buffer.to_ne_bytes());
        buf.extend_from_slice(&0i32.to_ne_bytes());
        buf.extend_from_slice(&self.width.to_ne_bytes());
        buf.extend_from_slice(&self.height.to_ne_bytes());
        buf.extend_from_slice(&((self.width * 4) as i32).to_ne_bytes());
        buf.extend_from_slice(&0u32.to_ne_bytes()); // ARGB8888
        self.send(pool, 0, &buf);
        Ok(())
    }

    fn read_configure(&mut self) -> Result<(), String> {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_millis(400) {
            if let Some(ev) = self.recv()? {
                if ev.object == self.layer && ev.opcode == 0 && ev.payload.len() >= 12 {
                    let serial = u32::from_ne_bytes(ev.payload[0..4].try_into().unwrap());
                    let w = u32::from_ne_bytes(ev.payload[4..8].try_into().unwrap());
                    let h = u32::from_ne_bytes(ev.payload[8..12].try_into().unwrap());
                    if w > 0 {
                        self.width = w as i32;
                    }
                    if h > 0 {
                        self.height = h as i32;
                    }
                    self.send(self.layer, 6, &serial.to_ne_bytes());
                    self.send(self.surface, 6, &[]);
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    fn pump_events(&mut self) -> Result<(), String> {
        while let Some(ev) = self.recv()? {
            if ev.object == self.layer && ev.opcode == 1 {
                platform::request_stop();
            }
            if ev.object == self.layer && ev.opcode == 0 && ev.payload.len() >= 4 {
                let serial = u32::from_ne_bytes(ev.payload[0..4].try_into().unwrap());
                self.send(self.layer, 6, &serial.to_ne_bytes());
            }
        }
        Ok(())
    }

    fn alloc(&mut self) -> u32 {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(2);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn bind(&mut self, global: &Global) -> u32 {
        let id = self.alloc();
        let mut p = Vec::new();
        p.extend_from_slice(&global.name.to_ne_bytes());
        put_string(&mut p, &global.interface);
        p.extend_from_slice(&global.version.min(4).to_ne_bytes());
        p.extend_from_slice(&id.to_ne_bytes());
        self.send(2, 0, &p);
        id
    }

    fn roundtrip(&mut self, callback: u32, globals: &mut Vec<Global>) -> Result<(), String> {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(2) {
            let Some(ev) = self.recv()? else { continue };
            if ev.object == 2 && ev.opcode == 0 {
                if let Some(g) = parse_global(&ev.payload) {
                    globals.push(g);
                }
            }
            if ev.object == callback {
                return Ok(());
            }
        }
        Err("wayland registry timed out".into())
    }

    fn send(&mut self, object: u32, opcode: u16, payload: &[u8]) {
        let _ = write_msg(&mut self.stream, object, opcode, payload, None);
    }

    fn send_fd(&mut self, object: u32, opcode: u16, payload: &[u8], fd: i32) -> Result<(), String> {
        write_msg(&mut self.stream, object, opcode, payload, Some(fd))
    }

    fn recv(&mut self) -> Result<Option<Event>, String> {
        let mut header = [0u8; 8];
        match self.stream.read_exact(&mut header) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => return Ok(None),
            Err(e) => return Err(e.to_string()),
        }
        let object = u32::from_ne_bytes(header[0..4].try_into().unwrap());
        let opcode = u16::from_ne_bytes(header[4..6].try_into().unwrap());
        let size = u16::from_ne_bytes(header[6..8].try_into().unwrap()) as usize;
        if size < 8 {
            return Err("short wayland header".into());
        }
        let mut payload = vec![0u8; size - 8];
        if !payload.is_empty() {
            self.stream.read_exact(&mut payload).map_err(|e| e.to_string())?;
        }
        Ok(Some(Event { object, opcode, payload }))
    }
}

impl Drop for LayerHost {
    fn drop(&mut self) {
        if self.surface != 0 {
            self.send(self.surface, 0, &[]);
            let _ = self.stream.flush();
        }
        if !self.map.is_null() {
            unsafe { libc::munmap(self.map as *mut libc::c_void, self.map_len) };
            self.map = std::ptr::null_mut();
        }
        if self.memfd >= 0 {
            unsafe { libc::close(self.memfd) };
            self.memfd = -1;
        }
    }
}

#[derive(Clone)]
struct Global {
    name: u32,
    interface: String,
    version: u32,
}

struct Event {
    object: u32,
    opcode: u16,
    payload: Vec<u8>,
}

fn parse_global(payload: &[u8]) -> Option<Global> {
    if payload.len() < 8 {
        return None;
    }
    let name = u32::from_ne_bytes(payload[0..4].try_into().ok()?);
    let (interface, rest) = take_string(&payload[4..])?;
    if rest.len() < 4 {
        return None;
    }
    let version = u32::from_ne_bytes(rest[0..4].try_into().ok()?);
    Some(Global { name, interface, version })
}

fn take_string(data: &[u8]) -> Option<(String, &[u8])> {
    if data.len() < 4 {
        return None;
    }
    let len = u32::from_ne_bytes(data[0..4].try_into().ok()?) as usize;
    let start = 4;
    let end = start + len;
    if data.len() < end {
        return None;
    }
    let bytes = &data[start..end.saturating_sub(1)];
    let text = String::from_utf8_lossy(bytes).into_owned();
    let padded = (end + 3) & !3;
    Some((text, &data[padded.min(data.len())..]))
}

fn put_string(out: &mut Vec<u8>, text: &str) {
    let bytes = text.as_bytes();
    let len = (bytes.len() + 1) as u32;
    out.extend_from_slice(&len.to_ne_bytes());
    out.extend_from_slice(bytes);
    out.push(0);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn u32_pair(a: u32, b: u32) -> [u8; 8] {
    let mut o = [0u8; 8];
    o[..4].copy_from_slice(&a.to_ne_bytes());
    o[4..].copy_from_slice(&b.to_ne_bytes());
    o
}

fn write_msg(stream: &mut UnixStream, object: u32, opcode: u16, payload: &[u8], fd: Option<i32>) -> Result<(), String> {
    let size = (8 + payload.len()) as u16;
    let mut msg = Vec::with_capacity(8 + payload.len());
    msg.extend_from_slice(&object.to_ne_bytes());
    msg.extend_from_slice(&opcode.to_ne_bytes());
    msg.extend_from_slice(&size.to_ne_bytes());
    msg.extend_from_slice(payload);
    if let Some(fd) = fd {
        send_with_fd(stream, &msg, fd)
    } else {
        stream.write_all(&msg).map_err(|e| e.to_string())
    }
}

fn send_with_fd(stream: &UnixStream, msg: &[u8], fd: i32) -> Result<(), String> {
    let mut iov = libc::iovec { iov_base: msg.as_ptr() as *mut libc::c_void, iov_len: msg.len() };
    let mut cmsg = [0u8; 24];
    let hdr = cmsg.as_mut_ptr() as *mut libc::cmsghdr;
    unsafe {
        (*hdr).cmsg_len = libc::CMSG_LEN(4) as _;
        (*hdr).cmsg_level = libc::SOL_SOCKET;
        (*hdr).cmsg_type = libc::SCM_RIGHTS;
        std::ptr::write_unaligned((hdr as *mut u8).add(std::mem::size_of::<libc::cmsghdr>()) as *mut i32, fd);
        let m = libc::msghdr {
            msg_name: std::ptr::null_mut(),
            msg_namelen: 0,
            msg_iov: &mut iov,
            msg_iovlen: 1,
            msg_control: cmsg.as_mut_ptr() as *mut libc::c_void,
            msg_controllen: libc::CMSG_SPACE(4) as _,
            msg_flags: 0,
        };
        let n = libc::sendmsg(stream.as_raw_fd(), &m, 0);
        if n < 0 {
            return Err("sendmsg failed".into());
        }
    }
    Ok(())
}
