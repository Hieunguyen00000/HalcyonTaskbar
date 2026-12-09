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
use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW, SetEvent};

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
    restore: OwnedHandle,
    apply: OwnedHandle,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub attached: bool,
    pub status: String,
}

impl TapSession {
    pub fn attach(explorer_pid: u32, dll_path: &str) -> Self {
        let lease = OwnedHandle::new(unsafe { CreateMutexW(std::ptr::null(), 1, wide(tap_events::HOST_LEASE).as_ptr()) });
        let restore = event(tap_events::RESTORE);
        let apply = event(tap_events::APPLY);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let dll = dll_path.to_string();
        let thread = std::thread::Builder::new()
            .name("halcyon-tap".into())
            .spawn(move || diag_thread(explorer_pid, dll, stop_thread))
            .ok();
        let attached = thread.is_some();
        Self { lease, restore, apply, stop, thread, attached, status: "starting".into() }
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
        self.signal_restore();
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn event(name: &str) -> OwnedHandle {
    let h = unsafe { CreateEventW(std::ptr::null(), 1, 0, wide(name).as_ptr()) };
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
