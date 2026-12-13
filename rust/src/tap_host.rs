//! Calls `InitializeXamlDiagnosticsEx` the same way the C# host does.
//! The diagnostics thread is STA and is joined on drop. Named events and the
//! host-lease mutex are kernel handles closed in `Drop`. No remote thread.

use crate::safety::{self, tap_events};
use crate::win_com::guid;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HANDLE};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW};
use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW, OpenEventW, ResetEvent, SetEvent, WaitForSingleObject};

const COINIT_APARTMENTTHREADED: u32 = 0x2;
const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x00000800;

struct OwnedHandle(HANDLE);

impl OwnedHandle {
    fn new(h: HANDLE) -> Self {
        Self(h)
    }
    fn raw(&self) -> HANDLE {
        self.0
    }
    fn is_null(&self) -> bool {
        self.0.is_null()
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
            self.0 = std::ptr::null_mut();
        }
    }
}

pub struct TapSession {
    lease: OwnedHandle,
    ready: OwnedHandle,
    restore: OwnedHandle,
    apply: OwnedHandle,
    stop_event: OwnedHandle,
    stopped: OwnedHandle,
    applied: OwnedHandle,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub attached: bool,
    pub status: String,
    ready_logged: bool,
    applied_logged: bool,
    last_status: String,
}

impl TapSession {
    /// No thread and no events. Used by `--smoke` so CI does not inject into Explorer.
    pub fn detached() -> Self {
        Self {
            lease: OwnedHandle::new(std::ptr::null_mut()),
            ready: OwnedHandle::new(std::ptr::null_mut()),
            restore: OwnedHandle::new(std::ptr::null_mut()),
            apply: OwnedHandle::new(std::ptr::null_mut()),
            stop_event: OwnedHandle::new(std::ptr::null_mut()),
            stopped: OwnedHandle::new(std::ptr::null_mut()),
            applied: OwnedHandle::new(std::ptr::null_mut()),
            stop: Arc::new(AtomicBool::new(true)),
            thread: None,
            attached: false,
            status: "smoke-detached".into(),
            ready_logged: true,
            applied_logged: true,
            last_status: String::new(),
        }
    }

    pub fn attach(explorer_pid: u32, dll_path: &str) -> Self {
        // The DLL OpenEvent's Ready after Advise. The name must already exist
        // or OpenEvent returns ERROR_FILE_NOT_FOUND (2). C# creates it first.
        let ready = event(tap_events::READY);
        let lease = OwnedHandle::new(unsafe { CreateMutexW(std::ptr::null(), 1, wide(tap_events::HOST_LEASE).as_ptr()) });
        let restore = event(tap_events::RESTORE);
        let apply = event(tap_events::APPLY);
        let stop_event = event(tap_events::STOP);
        let stopped = event(tap_events::STOPPED);
        let applied = event(tap_events::APPLIED);
        crate::host_log::line(&format!(
            "tap events ready_null={} lease_null={}",
            ready.is_null(),
            lease.is_null()
        ));
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let dll = dll_path.to_string();
        let thread = std::thread::Builder::new()
            .name("halcyon-tap".into())
            .spawn(move || diag_thread(explorer_pid, dll, stop_thread))
            .ok();
        let attached = thread.is_some();
        Self {
            lease,
            ready,
            restore,
            apply,
            stop_event,
            stopped,
            applied,
            stop,
            thread,
            attached,
            status: "starting".into(),
            ready_logged: false,
            applied_logged: false,
            last_status: String::new(),
        }
    }

    /// Log Ready and Applied once, and any change in tap-status.txt.
    /// The DLL writes `state=patched`, not `state=applied`. `applied` is the named event.
    pub fn poll_signals(&mut self) {
        if !self.ready_logged && signaled(&self.ready) {
            self.ready_logged = true;
            self.status = "ready".into();
            crate::host_log::line("tap ready signaled");
        }
        if !self.applied_logged && signaled(&self.applied) {
            self.applied_logged = true;
            crate::host_log::line("tap applied signaled");
        }
        if let Some(text) = read_tap_status() {
            if text != self.last_status {
                self.last_status = text.clone();
                crate::host_log::line(&format!("tap-status {text}"));
            }
        }
    }

    pub fn signal_restore(&self) {
        if !self.restore.is_null() {
            unsafe { SetEvent(self.restore.raw()) };
        }
    }

    pub fn signal_apply(&self) {
        if !self.apply.is_null() {
            unsafe { SetEvent(self.apply.raw()) };
        }
    }

    pub fn lease_held(&self) -> bool {
        !self.lease.is_null()
    }
}

impl Drop for TapSession {
    fn drop(&mut self) {
        if self.attached {
            self.signal_restore();
            // Let the in-Explorer worker see the restore event before the host
            // lease mutex is closed. Closing the lease first makes the watcher
            // log that the host left without handing the taskbar back.
            wait_restored();
        }
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn wait_restored() {
    let name = wide(crate::safety::tap_events::RESTORED);
    unsafe {
        let handle = OpenEventW(0x00100000, 0, name.as_ptr());
        if handle.is_null() {
            return;
        }
        WaitForSingleObject(handle, 1500);
        CloseHandle(handle);
    }
}

fn signaled(handle: &OwnedHandle) -> bool {
    if handle.is_null() {
        return false;
    }
    unsafe { WaitForSingleObject(handle.raw(), 0) == 0 }
}

fn read_tap_status() -> Option<String> {
    let path = crate::config::local_config_path().parent()?.join("tap-status.txt");
    let text = std::fs::read_to_string(path).ok()?;
    let one = text.replace("\r\n", " ").replace('\n', " ");
    Some(one.trim().to_string())
}

fn event(name: &str) -> OwnedHandle {
    // Manual-reset, nonsignaled. If a previous run left the name, reset it
    // the way TaskbarTapHost.CreateOrOpen + Reset does.
    let h = unsafe { CreateEventW(std::ptr::null(), 1, 0, wide(name).as_ptr()) };
    if !h.is_null() {
        unsafe { ResetEvent(h) };
    }
    OwnedHandle::new(h)
}

fn diag_thread(pid: u32, dll: String, stop: Arc<AtomicBool>) {
    unsafe {
        let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED);
        let _ = hr;
        let wux = LoadLibraryExW(wide("Windows.UI.Xaml.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if !wux.is_null() {
            let name = std::ffi::CString::new("InitializeXamlDiagnosticsEx").unwrap_or_default();
            if let Some(proc) = GetProcAddress(wux, name.as_ptr() as *const u8) {
                type Init = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, *mut windows_sys::core::GUID, *const u16) -> i32;
                let init: Init = std::mem::transmute(proc);
                let (d1, d2, d3, d4) = safety::tap_clsid_fields();
                let mut clsid = guid(d1, d2, d3, d4);
                let dll_w = wide(&dll);
                for n in 1..=safety::diag_endpoint_count() {
                    let ep = wide(&safety::diag_endpoint(n));
                    let hr = init(ep.as_ptr(), pid, std::ptr::null(), dll_w.as_ptr(), &mut clsid, std::ptr::null());
                    if hr >= 0 {
                        break;
                    }
                }
            }
        }
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        CoUninitialize();
        let _ = wux;
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[allow(dead_code)]
fn _bool(v: BOOL) -> bool {
    v != 0
}
