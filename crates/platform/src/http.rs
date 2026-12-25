//! One kind of request: send a little JSON, get a little JSON back. Slow, so never call it from the UI thread.
use crate::wide;
use std::ffi::c_void;
use windows::Win32::Networking::WinHttp::*;
use windows::core::*;

struct Handle(*mut c_void);
impl Handle { fn new(h: *mut c_void) -> Result<Self> { if h.is_null() { Err(Error::from_thread()) } else { Ok(Self(h)) } } }
impl Drop for Handle { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }

/// Answers longer than this are not for us.
const MOST: usize = 64 * 1024;

/// Returns the status and the text. Windows checks the certificate. Redirects are refused, so nothing is sent anywhere else.
pub fn post(url: &str, json: &str) -> Result<(u32, String)> {
    unsafe {
        let url = wide(url);
        let (mut host, mut path) = ([0u16; 256], [0u16; 1024]);
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, lpszHostName: PWSTR(host.as_mut_ptr()), dwHostNameLength: 256, lpszUrlPath: PWSTR(path.as_mut_ptr()), dwUrlPathLength: 1024, ..Default::default() };
        WinHttpCrackUrl(&url[..url.len() - 1], 0, &mut u)?;
        let secure = u.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;

        let agent = HSTRING::from(format!("{}/{}", shell_core::product::NAME.replace(' ', ""), shell_core::product::VERSION));
        let session = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 20_000)?;
        let server = Handle::new(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), u.nPort, 0))?;
        let request = Handle::new(WinHttpOpenRequest(server.0, w!("POST"), PCWSTR(path.as_ptr()), None, None, std::ptr::null(), if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
        WinHttpSetOption(Some(request.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes()))?;
        let headers: Vec<u16> = "Content-Type: application/json\r\nAccept: application/json".encode_utf16().collect();
        WinHttpSendRequest(request.0, Some(&headers), Some(json.as_ptr() as _), json.len() as u32, json.len() as u32, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;

        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut status as *mut _ as _), &mut size, std::ptr::null_mut())?;
        let mut body = vec![];
        loop {
            let (mut part, mut n) = ([0u8; 4096], 0);
            WinHttpReadData(request.0, part.as_mut_ptr() as _, part.len() as u32, &mut n)?;
            if n == 0 { break }
            body.extend_from_slice(&part[..n as usize]);
            if body.len() > MOST { return Err(Error::new(HRESULT(-1), "the answer is too long")) }
        }
        Ok((status, String::from_utf8_lossy(&body).into_owned()))
    }
}
