//! Fetching documents, and new versions of the program.
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::{ERROR_FILE_TOO_LARGE, E_INVALIDARG};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

pub fn get(url: &str) -> Result<String> {
    get_up_to(url, LIMIT)
}
/// The same for what may be longer.
pub fn get_up_to(url: &str, limit: usize) -> Result<String> {
    fetch(url, limit, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// Whether `host` is a local loopback address permitted to use unencrypted `http://`.
pub fn is_loopback_host(host: &str) -> bool {
    let h = host.trim_matches(['[', ']']);
    h.eq_ignore_ascii_case("localhost") || h == "127.0.0.1" || h == "::1"
}

/// Short-timeout `GET` strictly for local loopback services (such as Ollama's `/api/tags`).
pub fn get_local(url: &str) -> Result<String> {
    let mut out = vec![];
    request_stream("GET", url, &[], &[], true, (1500, 1500, 1500, 2500), 1 << 20, |_, chunk| {
        out.extend_from_slice(chunk);
        true
    })?;
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// Sends a UTF-8 JSON `POST` request and returns `(http_status, response_body)`.
/// Remote endpoints require `https://`; `http://` is only accepted for local loopback hosts when `allow_http_local` is true.
pub fn post_json(url: &str, headers: &[(String, String)], body: &str, allow_http_local: bool) -> Result<(u32, String)> {
    let mut out = vec![];
    let code = request_stream("POST", url, headers, body.as_bytes(), allow_http_local, (5000, 5000, 15_000, 90_000), 4 << 20, |_, chunk| {
        out.extend_from_slice(chunk);
        true
    })?;
    Ok((code, String::from_utf8_lossy(&out).into_owned()))
}

/// Sends a UTF-8 JSON `POST` request and streams response chunks live on HTTP 2xx via `on_chunk`.
/// Returning `false` from `on_chunk` aborts the read cleanly. On non-2xx responses the body is collected into `Err((code, body))`.
pub fn post_json_stream(url: &str, headers: &[(String, String)], body: &str, allow_http_local: bool, mut on_chunk: impl FnMut(&[u8]) -> bool) -> Result<std::result::Result<(), (u32, String)>> {
    let mut err_buf = vec![];
    let code = request_stream("POST", url, headers, body.as_bytes(), allow_http_local, (5000, 5000, 15_000, 90_000), 8 << 20, |status, chunk| {
        if (200..300).contains(&status) {
            on_chunk(chunk)
        } else {
            err_buf.extend_from_slice(chunk);
            err_buf.len() < 65_536
        }
    })?;
    if (200..300).contains(&code) {
        Ok(Ok(()))
    } else {
        Ok(Err((code, String::from_utf8_lossy(&err_buf).into_owned())))
    }
}

#[allow(clippy::too_many_arguments)]
fn request_stream(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    allow_http_local: bool,
    timeouts: (i32, i32, i32, i32),
    limit: usize,
    mut on_chunk: impl FnMut(u32, &[u8]) -> bool,
) -> Result<u32> {
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        if wide.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        let host_slice = std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize);
        let host_str = String::from_utf16_lossy(host_slice);
        let secure = match u.nScheme {
            WINHTTP_INTERNET_SCHEME_HTTPS => true,
            WINHTTP_INTERNET_SCHEME_HTTP if allow_http_local && is_loopback_host(&host_str) => false,
            _ => return Err(E_INVALIDARG.into()),
        };
        let host = HSTRING::from_wide(host_slice);
        // SAFETY: the host pointer lies inside wide, which outlives this block.
        let after = u.lpszHostName.0.offset_from(wide.as_ptr()) as usize + u.dwHostNameLength as usize;
        let path = HSTRING::from_wide(&request_path(&wide[after..]));
        let agent = HSTRING::from(concat!("Smooth/", env!("CARGO_PKG_VERSION")));
        let access = if secure { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY } else { WINHTTP_ACCESS_TYPE_NO_PROXY };
        let s = Handle::new(WinHttpOpen(&agent, access, None, None, 0))?;
        WinHttpSetTimeouts(s.0, timeouts.0, timeouts.1, timeouts.2, timeouts.3)?;
        let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
        let verb = HSTRING::from(method);
        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let r = Handle::new(WinHttpOpenRequest(c.0, &verb, &path, None, None, std::ptr::null(), flags))?;
        let mut hdr_text = String::new();
        if !body.is_empty() {
            hdr_text.push_str("Content-Type: application/json; charset=utf-8\r\n");
        }
        for (k, v) in headers {
            if !k.contains(['\r', '\n']) && !v.contains(['\r', '\n']) {
                hdr_text.push_str(k);
                hdr_text.push_str(": ");
                hdr_text.push_str(v);
                hdr_text.push_str("\r\n");
            }
        }
        let hdr_wide: Vec<u16> = hdr_text.encode_utf16().collect();
        let hdr_opt = (!hdr_wide.is_empty()).then_some(hdr_wide.as_slice());
        let body_ptr = (!body.is_empty()).then_some(body.as_ptr() as *const c_void);
        let body_len = body.len() as u32;
        WinHttpSendRequest(r.0, hdr_opt, body_ptr, body_len, body_len, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        let mut total = 0usize;
        let mut b = [0u8; 2048];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 || total > limit {
                break;
            }
            total += n as usize;
            if !on_chunk(code, &b[..n as usize]) {
                break;
            }
        }
        Ok(code)
    }
}

/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// What is longer than `limit` bytes is an error: a part of it could be taken for the whole. `so_far` hears how many there are.
pub fn fetch(url: &str, limit: usize, mut so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        // A length of 0 tells WinHTTP to look for a terminating NUL, which wide does not have.
        if wide.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Nothing the shell fetches has a reason to travel unencrypted.
        if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        // SAFETY: the host pointer lies inside wide, which outlives this block.
        let after = u.lpszHostName.0.offset_from(wide.as_ptr()) as usize + u.dwHostNameLength as usize;
        let path = HSTRING::from_wide(&request_path(&wide[after..]));
        let agent = HSTRING::from(concat!("Smooth/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10000)?;
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 {
                break;
            }
            if out.len() + n as usize > limit {
                return Err(ERROR_FILE_TOO_LARGE.into());
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
        }
        Ok(out)
    }
}

/// What follows the host in a URL, as the path of a request: `:port` is dropped, a missing path
/// becomes `/` (also before a query), and the `#fragment` is never sent.
fn request_path(rest: &[u16]) -> Vec<u16> {
    let rest = rest.strip_prefix(&[b':' as u16]).map_or(rest, |r| {
        let n = r.iter().take_while(|c| (b'0' as u16..=b'9' as u16).contains(c)).count();
        &r[n..]
    });
    let rest = &rest[..rest.iter().position(|c| *c == b'#' as u16).unwrap_or(rest.len())];
    let mut out = vec![];
    if rest.first() != Some(&(b'/' as u16)) {
        out.push(b'/' as u16);
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path(s: &str) -> String {
        String::from_utf16(&request_path(&s.encode_utf16().collect::<Vec<_>>())).unwrap()
    }
    #[test]
    fn a_missing_path_is_the_root() {
        assert_eq!(path(""), "/");
        assert_eq!(path("?ics=1"), "/?ics=1");
        assert_eq!(path(":8443"), "/");
        assert_eq!(path(":8443?x=1#f"), "/?x=1");
    }
    #[test]
    fn paths_stay_and_fragments_go() {
        assert_eq!(path("/a/b?x=1#frag"), "/a/b?x=1");
        assert_eq!(path(":443/cal.ics#top"), "/cal.ics");
    }
    #[test]
    fn only_https_is_fetched() {
        assert!(fetch("http://example.com/a", 10, |_| {}).is_err());
        assert!(fetch("", 10, |_| {}).is_err());
    }
    #[test]
    fn post_json_only_allows_http_on_loopback_hosts() {
        assert!(is_loopback_host("localhost"));
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("[::1]"));
        assert!(!is_loopback_host("192.168.1.10"));
        assert!(!is_loopback_host("example.com"));
        assert!(post_json("http://example.com/v1/chat/completions", &[], "{}", true).is_err());
        assert!(post_json("http://127.0.0.1:11434/api/chat", &[], "{}", false).is_err());
    }
}
