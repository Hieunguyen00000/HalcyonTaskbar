//! Download a verified `halcyon-taskbar.exe` with WinHTTP. The caller has already
//! refused Store packages and any `AudioTaskbar*` asset.

use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
};

pub fn download(url: &str) -> Result<Vec<u8>, String> {
    let (host, path, https) = split_url(url).ok_or_else(|| "bad url".to_string())?;
    unsafe {
        let session = WinHttpOpen(wide("HalcyonTaskbar").as_ptr(), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, std::ptr::null(), std::ptr::null(), 0);
        if session.is_null() {
            return Err("WinHttpOpen".into());
        }
        let connect = WinHttpConnect(session, wide(&host).as_ptr(), if https { 443 } else { 80 }, 0);
        if connect.is_null() {
            WinHttpCloseHandle(session);
            return Err("WinHttpConnect".into());
        }
        let flags = if https { 0x0080_0000u32 } else { 0 };
        let request = WinHttpOpenRequest(connect, wide("GET").as_ptr(), wide(&path).as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), flags);
        if request.is_null() {
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest".into());
        }
        let sent = WinHttpSendRequest(request, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0);
        let received = sent != 0 && WinHttpReceiveResponse(request, std::ptr::null_mut()) != 0;
        let mut body = Vec::new();
        if received {
            loop {
                let mut avail = 0u32;
                if WinHttpQueryDataAvailable(request, &mut avail) == 0 || avail == 0 {
                    break;
                }
                let mut buf = vec![0u8; avail as usize];
                let mut read = 0u32;
                if WinHttpReadData(request, buf.as_mut_ptr() as *mut _, avail, &mut read) == 0 {
                    break;
                }
                buf.truncate(read as usize);
                body.extend_from_slice(&buf);
                if body.len() > 80 * 1024 * 1024 {
                    break;
                }
            }
        }
        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connect);
        WinHttpCloseHandle(session);
        if body.is_empty() {
            Err("empty download".into())
        } else {
            Ok(body)
        }
    }
}

pub fn split_url(url: &str) -> Option<(String, String, bool)> {
    let https = url.starts_with("https://");
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.split(':').next()?.to_string();
    if host.is_empty() {
        return None;
    }
    Some((host, format!("/{path}"), https))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
