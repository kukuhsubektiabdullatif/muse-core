//! Klien HTTPS Webshare (WinHTTP) + pesan error ramah.
//!
//! Dipakai kelompok kuota (`quota_groups.rs`) untuk membaca daftar proxy
//! dan kuota resmi Webshare dari API key pengguna, dan cek update GitHub
//! (token kosong). API key hanya dikirim pada permintaan itu, tidak pernah
//! disimpan di berkas ini atau dikirim ke UI.

/// Parses a Webshare error body (`{"detail": "..."}` / `{"detail": {...}}`)
/// into a short, user-facing Indonesian message.
pub fn describe_error(status: u16, body: &str) -> String {
    let detail = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| value.get("detail").cloned())
        .and_then(|detail| match detail {
            serde_json::Value::String(text) => Some(text),
            serde_json::Value::Object(map) => map
                .values()
                .next()
                .and_then(|v| v.as_str().map(str::to_string)),
            _ => None,
        });
    let reason = match status {
        401 => "API key Webshare tidak valid".to_string(),
        403 => "akses Webshare ditolak (cek paket/API key)".to_string(),
        429 => "terlalu banyak permintaan ke Webshare, coba lagi sebentar".to_string(),
        400 => "permintaan ke Webshare tidak valid".to_string(),
        404 => "resource Webshare tidak ditemukan".to_string(),
        _ if (500..600).contains(&status) => "server Webshare sedang bermasalah".to_string(),
        _ => format!("Webshare menjawab HTTP {status}"),
    };
    match detail {
        Some(text) if !text.trim().is_empty() => format!("{reason}: {}", text.trim()),
        _ => reason,
    }
}

// ---------------------------------------------------------------------------
// HTTPS GET (WinHTTP — TLS is provided by Windows, no extra crates)
// ---------------------------------------------------------------------------

/// What the HTTP layer returns; split so the pure parsers above stay testable
/// without network access.
pub struct HttpReply {
    pub status: u16,
    pub body: String,
}

/// GETs an HTTPS URL with a bearer-style `Authorization: Token <key>` header.
#[cfg(windows)]
pub fn https_get_token(url: &str, token: &str) -> Result<HttpReply, String> {
    use ::windows::core::HSTRING;
    use ::windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
        WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
        WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
        WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
        WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    };
    use std::ptr::{null, null_mut};

    let parsed = url::Url::parse(url).map_err(|e| format!("URL Webshare tidak valid: {e}"))?;
    if parsed.scheme() != "https" {
        return Err("URL Webshare harus https".into());
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| "URL Webshare tidak punya host".to_string())?
        .to_string();
    let path = if parsed.path().is_empty() { "/" } else { parsed.path() };
    let path = match parsed.query() {
        Some(query) => format!("{path}?{query}"),
        None => path.to_string(),
    };
    let host_w = HSTRING::from(host.as_str());
    let path_w = HSTRING::from(path.as_str());
    let verb_w = HSTRING::from("GET");
    // Token kosong = GET anonim (cek update GitHub); GitHub menolak header
    // Authorization kosong dan mewajibkan User-Agent.
    let headers = if token.is_empty() {
        "Accept: application/vnd.github+json\r\nUser-Agent: MuseRoom\r\n".to_string()
    } else {
        format!("Authorization: Token {token}\r\nAccept: application/json\r\n")
    };
    let headers_w: Vec<u16> = headers.encode_utf16().collect();

    // WinHTTP is a raw Win32 API: every handle must be closed on every path.
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: handle came from a WinHttp* function and is closed once.
                let _ = unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }

    // SAFETY: all pointers passed below are valid for the duration of the calls
    // (wide strings live on this stack frame; buffers are sized from WinHTTP's
    // own length queries).
    unsafe {
        let agent = HSTRING::from("museroom");
        let session = Handle(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0));
        if session.0.is_null() {
            return Err("gagal memulai WinHTTP untuk Webshare".into());
        }
        // Keep the handshake bounded; 15s is plenty for Webshare.
        let _ = WinHttpSetTimeouts(session.0, 10_000, 15_000, 15_000, 25_000);
        let tls: u32 = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
        let tls_bytes = tls.to_ne_bytes();
        let _ = WinHttpSetOption(Some(session.0), WINHTTP_OPTION_SECURE_PROTOCOLS, Some(&tls_bytes));
        // Follow redirects but never downgrade https → http.
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_ne_bytes();
        let _ = WinHttpSetOption(Some(session.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy));

        let connect = Handle(WinHttpConnect(session.0, &host_w, INTERNET_DEFAULT_HTTPS_PORT, 0));
        if connect.0.is_null() {
            return Err("gagal menyambung ke server Webshare".into());
        }
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            &verb_w,
            &path_w,
            None,
            None,
            null(),
            WINHTTP_FLAG_SECURE,
        ));
        if request.0.is_null() {
            return Err("gagal membuat permintaan Webshare".into());
        }
        WinHttpSendRequest(request.0, Some(&headers_w), None, 0, 0, 0)
            .map_err(|e| format!("gagal mengirim permintaan Webshare: {}", winhttp_error(&e)))?;
        WinHttpReceiveResponse(request.0, null_mut())
            .map_err(|e| format!("gagal menerima jawaban Webshare: {}", winhttp_error(&e)))?;

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some((&mut status as *mut u32).cast()),
            &mut status_len,
            null_mut(),
        );

        // Read up to 2 MiB (a 10-proxy page is a few KB; this only guards a
        // runaway/broken response).
        let mut body: Vec<u8> = Vec::new();
        const MAX_BODY: usize = 2 * 1024 * 1024;
        loop {
            let mut available: u32 = 0;
            WinHttpQueryDataAvailable(request.0, &mut available)
                .map_err(|e| format!("gagal membaca jawaban Webshare: {}", winhttp_error(&e)))?;
            if available == 0 {
                break;
            }
            let want = (available as usize).min(64 * 1024).min(MAX_BODY - body.len());
            if want == 0 {
                break;
            }
            let mut chunk = vec![0u8; want];
            let mut read: u32 = 0;
            WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), want as u32, &mut read)
                .map_err(|e| format!("gagal membaca jawaban Webshare: {}", winhttp_error(&e)))?;
            if read == 0 {
                break;
            }
            chunk.truncate(read as usize);
            body.extend_from_slice(&chunk);
        }
        Ok(HttpReply { status: status as u16, body: String::from_utf8_lossy(&body).to_string() })
    }
}

/// Short Win32 message for a `windows::core::Error` (keeps the numeric code).
#[cfg(windows)]
fn winhttp_error(err: &::windows::core::Error) -> String {
    let code = err.code().0 as u32;
    format!("{err} (0x{code:08X})")
}

#[cfg(not(windows))]
pub fn https_get_token(_url: &str, _token: &str) -> Result<HttpReply, String> {
    Err("impor Webshare hanya tersedia di Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webshare_error_messages_are_friendly() {
        assert!(describe_error(401, "{}").contains("API key"));
        assert!(describe_error(403, r#"{"detail":"Upgrade required"}"#).contains("Upgrade required"));
        assert!(describe_error(429, "").contains("terlalu banyak"));
        assert!(describe_error(502, "").contains("bermasalah"));
        assert!(describe_error(418, "").contains("HTTP 418"));
    }
}
