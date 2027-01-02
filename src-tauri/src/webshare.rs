//! Webshare import — Gemuse feature #2.
//!
//! The user pastes a Webshare API key and an optional country code (ISO
//! 3166-1 alpha-2, empty = any country) into the VPS screen popup. The core
//! fetches the first proxy of the account through Webshare's REST API
//! (`GET https://proxy.webshare.io/api/v2/proxy/list/`) and the shared
//! credentials from the plan configuration (`proxy_config/status`), then
//! stores it as a normal `socks` VPS profile (`VpsStore::save_profile`), so
//! the password is sealed with DPAPI like any other VPS secret.
//!
//! "API key hanya dipakai sekali": the key is sent only with that request and
//! never persisted or emitted to the UI.

use crate::vps::{VpsInput, VpsMode};
use serde::Deserialize;

/// Webshare proxy list endpoint (direct mode; residential plans may need the
/// backbone list, so the caller retries without the filter when empty).
const LIST_URL: &str = "https://proxy.webshare.io/api/v2/proxy/list/";
/// Shared credentials of the account's default proxy list.
const CONFIG_URL: &str = "https://proxy.webshare.io/api/v2/proxy/config/status/";

/// One entry of the Webshare proxy list response.
#[derive(Clone, Debug, Deserialize)]
pub struct WebshareProxy {
    pub username: String,
    pub password: String,
    pub proxy_address: String,
    pub port: u16,
    #[serde(default)]
    pub valid: bool,
    #[serde(default)]
    pub country_code: String,
}

#[derive(Clone, Debug, Deserialize)]
struct ListResponse {
    #[serde(default)]
    results: Vec<WebshareProxy>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ConfigStatus {
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
}

/// Normalizes the country input (`"us"` → `"US"`, `"zz"` / empty → `None`).
/// Returns an Indonesian validation error for anything that is not a 2-letter
/// code.
pub fn normalize_country(raw: &str) -> Result<Option<String>, String> {
    let code = raw.trim().to_uppercase();
    if code.is_empty() || code == "ZZ" {
        return Ok(None);
    }
    if code.len() != 2 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err("kode negara harus 2 huruf (mis. US) atau kosong".into());
    }
    Ok(Some(code))
}

/// Builds the validated proxy list URL for `country` (optional alpha-2).
/// Always requests at least one result and orders by the newest proxies.
pub fn list_url(country: Option<&str>) -> String {
    let mut url = format!("{LIST_URL}?mode=direct&page=1&page_size=10");
    if let Some(country) = country {
        url.push_str("&country_code__in=");
        url.push_str(country);
    }
    url
}

/// Picks the profile name from the Webshare data: `Webshare <COUNTRY>` (or
/// `Webshare` when no country is known), avoiding collisions with existing
/// names by appending a number (`Webshare US 2`, ...).
pub fn profile_name(country: Option<&str>, existing: &[String]) -> String {
    let base = match country {
        Some(country) if !country.is_empty() => format!("Webshare {country}"),
        _ => "Webshare".to_string(),
    };
    if !existing.iter().any(|n| n == &base) {
        return base;
    }
    let mut n = 2u32;
    loop {
        let candidate = format!("{base} {n}");
        if !existing.iter().any(|n| n == &candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// The first usable proxy in a list response: a valid entry wins (its missing
/// credentials may come from the plan config); otherwise the first entry with
/// its own credentials, then the first with an address at all.
fn pick_proxy(list: &[WebshareProxy]) -> Option<&WebshareProxy> {
    let has_address = |p: &&WebshareProxy| !p.proxy_address.trim().is_empty();
    let has_user = |p: &&WebshareProxy| !p.username.trim().is_empty();
    list.iter()
        .find(|p| p.valid && has_address(p) && has_user(p))
        .or_else(|| list.iter().find(|p| p.valid && has_address(p)))
        .or_else(|| list.iter().find(|p| has_address(p) && has_user(p)))
        .or_else(|| list.iter().find(has_address))
}

/// Result of the Webshare import: a ready-to-save SOCKS5 profile input plus
/// the password (kept separate so it is sealed by `VpsStore::save_profile`).
#[derive(Clone, Debug)]
pub struct ImportedProfile {
    pub input: VpsInput,
    pub secret: String,
}

/// Parses the proxy list + config status JSON into a SOCKS5 VPS input.
/// `config` supplies the shared username/password for entries that omit them.
pub fn build_profile(
    list_json: &str,
    config_json: Option<&str>,
    wanted_country: Option<&str>,
    existing_names: &[String],
) -> Result<ImportedProfile, String> {
    let list: ListResponse =
        serde_json::from_str(list_json).map_err(|_| "jawaban Webshare tidak bisa dibaca".to_string())?;
    let config: ConfigStatus = config_json
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let Some(proxy) = pick_proxy(&list.results) else {
        return Err(match wanted_country {
            Some(country) => format!("tidak ada proxy Webshare untuk negara {country}"),
            None => "daftar proxy Webshare kosong".into(),
        });
    };
    // Per-proxy credentials win; the plan's shared config fills in the gaps.
    let username = if proxy.username.trim().is_empty() {
        config.username.trim().to_string()
    } else {
        proxy.username.trim().to_string()
    };
    let password = if proxy.password.is_empty() {
        config.password.clone()
    } else {
        proxy.password.clone()
    };
    let host = proxy.proxy_address.trim().to_lowercase();
    if host.is_empty() {
        return Err("jawaban Webshare tidak berisi alamat proxy".into());
    }
    if username.is_empty() || password.is_empty() {
        return Err("kredensial proxy Webshare tidak ditemukan".into());
    }
    let country = if proxy.country_code.trim().is_empty() {
        wanted_country.map(str::to_string)
    } else {
        Some(proxy.country_code.trim().to_uppercase())
    };
    Ok(ImportedProfile {
        input: VpsInput {
            id: None,
            name: profile_name(country.as_deref(), existing_names),
            mode: VpsMode::Socks,
            host,
            port: proxy.port,
            user: username,
            auth: Default::default(),
            key_path: String::new(),
            local_port: 0,
            negara: country.clone().unwrap_or_default(),
        },
        secret: password,
    })
}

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
        let agent = HSTRING::from("musecore");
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

/// Full flow: validate country → list proxies (direct list, then backbone for
/// residential plans) → shared config → build a `socks` profile. Blocking (run
/// it in a blocking task from the async command).
pub fn fetch_profile(api_key: &str, country_raw: &str, existing_names: &[String]) -> Result<ImportedProfile, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("API key Webshare wajib diisi".into());
    }
    if key.chars().any(|c| c.is_whitespace() || c.is_control()) || key.chars().count() > 256 {
        return Err("API key Webshare tidak valid".into());
    }
    let wanted = normalize_country(country_raw)?;
    fetch_profile_with(|url| get_token(url, key), wanted.as_deref(), existing_names)
}

/// Network-free shell of `fetch_profile`: `get` performs the token GET (the
/// API key already lives in its closure), so the list→backbone→config flow is
/// testable against canned responses.
fn fetch_profile_with<F>(
    get: F,
    wanted: Option<&str>,
    existing_names: &[String],
) -> Result<ImportedProfile, String>
where
    F: Fn(&str) -> Result<HttpReply, String>,
{
    // Direct list first (datacenter/static plans); residential plans only
    // answer in backbone mode.
    let mut list = get(&list_url(wanted))?;
    if list.status == 200 && !has_proxy(&list.body) && wanted.is_none() {
        let backbone = format!("{LIST_URL}?mode=backbone&page=1&page_size=10");
        if let Ok(reply) = get(&backbone) {
            if reply.status == 200 && has_proxy(&reply.body) {
                list = reply;
            }
        }
    }
    if list.status != 200 {
        return Err(describe_error(list.status, &list.body));
    }
    let config = get(CONFIG_URL).ok().map(|r| r.body);
    build_profile(&list.body, config.as_deref(), wanted, existing_names)
}

fn get_token(url: &str, key: &str) -> Result<HttpReply, String> {
    https_get_token(url, key)
}

fn has_proxy(list_json: &str) -> bool {
    serde_json::from_str::<ListResponse>(list_json)
        .map(|list| pick_proxy(&list.results).is_some())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{
      "count": 2,
      "next": null,
      "results": [
        {"id":"d-1","username":"user1","password":"pass1","proxy_address":"1.2.3.4","port":8168,"valid":true,"country_code":"us"},
        {"id":"d-2","username":"user2","password":"pass2","proxy_address":"5.6.7.8","port":9000,"valid":false,"country_code":"DE"}
      ]
    }"#;

    #[test]
    fn country_code_is_normalized_and_validated() {
        assert_eq!(normalize_country(""), Ok(None));
        assert_eq!(normalize_country("  "), Ok(None));
        assert_eq!(normalize_country("zz"), Ok(None));
        assert_eq!(normalize_country("us"), Ok(Some("US".into())));
        assert_eq!(normalize_country(" De "), Ok(Some("DE".into())));
        assert!(normalize_country("USA").is_err());
        assert!(normalize_country("U1").is_err());
    }

    #[test]
    fn list_url_filters_by_country_when_given() {
        let plain = list_url(None);
        assert!(plain.starts_with("https://proxy.webshare.io/api/v2/proxy/list/?mode=direct"));
        assert!(!plain.contains("country_code__in"));
        let us = list_url(Some("US"));
        assert!(us.contains("country_code__in=US"));
        assert!(us.contains("page_size=10"));
    }

    #[test]
    fn profile_name_avoids_duplicates() {
        let names = vec!["Webshare US".to_string(), "Webshare US 2".to_string()];
        assert_eq!(profile_name(Some("US"), &["Lain".to_string()]), "Webshare US");
        assert_eq!(profile_name(Some("US"), &names), "Webshare US 3");
        assert_eq!(profile_name(None, &[]), "Webshare");
        assert_eq!(profile_name(None, &["Webshare".to_string()]), "Webshare 2");
    }

    #[test]
    fn picks_first_valid_proxy_and_builds_socks_profile() {
        let imported = build_profile(LIST, None, Some("US"), &[]).unwrap();
        let input = imported.input;
        assert_eq!(input.mode, VpsMode::Socks);
        assert_eq!(input.host, "1.2.3.4");
        assert_eq!(input.port, 8168);
        assert_eq!(input.user, "user1");
        assert_eq!(imported.secret, "pass1");
        assert_eq!(input.name, "Webshare US");
        assert_eq!(input.local_port, 0);
        assert_eq!(input.id, None);
    }

    #[test]
    fn skips_invalid_entry_and_uses_plan_config_when_credentials_missing() {
        let list = r#"{"results":[
            {"username":"","password":"","proxy_address":"9.9.9.9","port":1080,"valid":false},
            {"username":"","password":"","proxy_address":"7.7.7.7","port":8111,"valid":true,"country_code":"FR"}
        ]}"#;
        let config = r#"{"username":"planuser","password":"planpass"}"#;
        let imported = build_profile(list, Some(config), None, &[]).unwrap();
        assert_eq!(imported.input.host, "7.7.7.7");
        assert_eq!(imported.input.port, 8111);
        assert_eq!(imported.input.user, "planuser");
        assert_eq!(imported.secret, "planpass");
        assert_eq!(imported.input.name, "Webshare FR");

        // With no valid entry and no plan config an invalid proxy falls back
        // to its own credentials instead of failing.
        let only_invalid = r#"{"results":[
            {"username":"u","password":"p","proxy_address":"9.9.9.9","port":1080,"valid":false}
        ]}"#;
        let fallback = build_profile(only_invalid, None, None, &[]).unwrap();
        assert_eq!(fallback.input.host, "9.9.9.9");
        assert_eq!(fallback.input.user, "u");
        assert_eq!(fallback.secret, "p");
    }

    #[test]
    fn empty_or_broken_list_is_a_clear_error() {
        let empty = r#"{"count":0,"results":[]}"#;
        assert!(build_profile(empty, None, Some("JP"), &[]).unwrap_err().contains("JP"));
        assert!(build_profile("bukan json", None, None, &[]).unwrap_err().contains("tidak bisa dibaca"));
        let no_creds = r#"{"results":[{"username":"","password":"","proxy_address":"1.2.3.4","port":80,"valid":true}]}"#;
        assert!(build_profile(no_creds, None, None, &[]).unwrap_err().contains("kredensial"));
    }

    /// Live check (needs network): an invalid key must come back as the
    /// friendly 401 message, which also proves the WinHTTP TLS path works.
    #[test]
    #[ignore = "network"]
    fn live_invalid_key_reports_401() {
        let err = fetch_profile("0000000000000000000000000000000000000000", "", &[]).unwrap_err();
        assert!(err.contains("API key Webshare tidak valid"), "unexpected: {err}");
    }

    #[test]
    fn flow_falls_back_to_backbone_for_empty_direct_list() {
        use std::cell::RefCell;
        let calls: RefCell<Vec<String>> = RefCell::new(Vec::new());
        let result = fetch_profile_with(
            |url| {
                calls.borrow_mut().push(url.to_string());
                if url.contains("mode=direct") {
                    Ok(HttpReply { status: 200, body: r#"{"results":[]}"#.into() })
                } else if url.contains("mode=backbone") {
                    Ok(HttpReply {
                        status: 200,
                        body: r#"{"results":[{"username":"bk","password":"bp","proxy_address":"10.0.0.1","port":1080,"valid":true,"country_code":"SG"}]}"#.into(),
                    })
                } else {
                    Ok(HttpReply { status: 200, body: r#"{"username":"","password":""}"#.into() })
                }
            },
            None,
            &[],
        )
        .unwrap();
        assert_eq!(calls.borrow().len(), 3, "direct -> backbone -> config: {:?}", calls.borrow());
        assert!(calls.borrow()[1].contains("mode=backbone"));
        assert_eq!(result.input.host, "10.0.0.1");
        assert_eq!(result.input.user, "bk");
        assert_eq!(result.secret, "bp");
        assert_eq!(result.input.name, "Webshare SG");
    }

    #[test]
    fn flow_reports_http_errors_without_calling_config() {
        let result = fetch_profile_with(
            |_| Ok(HttpReply { status: 401, body: r#"{"detail":"Invalid token."}"#.into() }),
            None,
            &[],
        );
        let err = result.unwrap_err();
        assert!(err.contains("API key Webshare tidak valid"), "{err}");
        assert!(err.contains("Invalid token."), "{err}");
    }

    #[test]
    fn webshare_error_messages_are_friendly() {
        assert!(describe_error(401, "{}").contains("API key"));
        assert!(describe_error(403, r#"{"detail":"Upgrade required"}"#).contains("Upgrade required"));
        assert!(describe_error(429, "").contains("terlalu banyak"));
        assert!(describe_error(502, "").contains("bermasalah"));
        assert!(describe_error(418, "").contains("HTTP 418"));
    }
}
