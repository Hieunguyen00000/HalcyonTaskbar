//! COM pointer that releases on drop. Used by UI Automation and WASAPI.

use std::ffi::c_void;

pub struct ComPtr(*mut c_void);

impl ComPtr {
    pub fn null() -> Self {
        Self(std::ptr::null_mut())
    }

    pub fn from_raw(p: *mut c_void) -> Self {
        Self(p)
    }

    pub fn as_ptr(&self) -> *mut c_void {
        self.0
    }

    pub fn is_null(&self) -> bool {
        self.0.is_null()
    }

    /// Hand the pointer to another owner. This wrapper will not release it.
    pub fn into_raw(mut self) -> *mut c_void {
        let p = self.0;
        self.0 = std::ptr::null_mut();
        p
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        if self.0.is_null() {
            return;
        }
        unsafe {
            type Release = unsafe extern "system" fn(*mut c_void) -> u32;
            let vt = *(self.0 as *const *const usize);
            let fp = *vt.add(2);
            let release: Release = std::mem::transmute(fp);
            release(self.0);
            self.0 = std::ptr::null_mut();
        }
    }
}

pub unsafe fn vtable_fn<T>(obj: *mut c_void, slot: usize) -> T {
    let vt = *(obj as *const *const usize);
    let fp = *vt.add(slot);
    std::mem::transmute_copy(&fp)
}

pub fn guid(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> windows_sys::core::GUID {
    windows_sys::core::GUID { data1: d1, data2: d2, data3: d3, data4: d4 }
}
