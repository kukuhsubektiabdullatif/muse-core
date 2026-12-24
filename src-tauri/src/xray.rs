//! VLESS & VMess link parser and Xray-core JSON config builder.
//!
//! Converts a `vless://...` URI or `vmess://...` link (both `v2rayN` base64 JSON
//! and standard URI form) into a validated [`ParsedLink`] and an in-memory Xray
//! configuration that listens on `127.0.0.1:<local_port>` (SOCKS5, no-auth).
//!
//! Security: raw links and generated configs carry UUIDs / keys and are passed
//! to `xray.exe -format json -config stdin:` over a pipe — never written to
//! temporary files on disk and never sent back to the UI.

use crate::vps::VpsMode;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// Maximum accepted raw link/file size (64 KB).
pub const MAX_LINK_LEN: usize = 65_536;

const ALLOWED_CIPHERS: &[&str] = &[
    "auto",
    "aes-128-gcm",
    "chacha20-poly1305",
    "none",
    "zero",
];

const ALLOWED_FLOWS: &[&str] = &[
    "",
    "xtls-rprx-vision",
    "xtls-rprx-vision-udp443",
];

const ALLOWED_FINGERPRINTS: &[&str] = &[
    "",
    "chrome",
    "firefox",
    "safari",
    "ios",
    "android",
    "edge",
    "360",
    "qq",
    "random",
    "randomized",
    "randomizednoalpn",
    "unsafe",
];

const ALLOWED_XHTTP_MODES: &[&str] = &[
    "",
    "auto",
    "packet-up",
    "stream-up",
    "stream-one",
];

/// Validated VLESS/VMess link metadata + normalised link string.
#[derive(Clone, Debug)]
pub struct ParsedLink {
    #[cfg_attr(not(test), allow(dead_code))]
    pub mode: VpsMode,
    /// Remote server hostname or IP (IPv6 without brackets for Xray `address`,
    /// bracketed form preserved in `display_host` when needed).
    #[cfg_attr(not(test), allow(dead_code))]
    pub server: String,
    pub display_host: String,
    pub port: u16,
    /// Optional profile label from `#fragment` or VMess `ps`.
    pub name: String,
    /// Trimmed single-line link ready to be sealed with DPAPI.
    pub raw: String,
    outbound: Value,
}

impl ParsedLink {
    /// Builds the complete Xray JSON config with a local SOCKS5 inbound on
    /// `127.0.0.1:<local_port>`.
    pub fn build_config(&self, local_port: u16) -> Value {
        json!({
            "log": {
                "loglevel": "error"
            },
            "inbounds": [
                {
                    "listen": "127.0.0.1",
                    "port": local_port,
                    "protocol": "socks",
                    "settings": {
                        "auth": "noauth",
                        "udp": true
                    }
                }
            ],
            "outbounds": [
                self.outbound.clone()
            ]
        })
    }
}

/// Locates `xray.exe` across bundled resource directories, executable folder,
/// dev `src-tauri/bin`, app data folder, and `PATH`.
pub fn find_xray_exe(app: Option<&AppHandle>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(app) = app {
        if let Ok(res) = app.path().resource_dir() {
            candidates.push(res.join("bin").join("xray.exe"));
            candidates.push(res.join("xray.exe"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("bin").join("xray.exe"));
            candidates.push(dir.join("xray.exe"));
            candidates.push(dir.join("resources").join("bin").join("xray.exe"));
            candidates.push(dir.join("resources").join("xray.exe"));
        }
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("bin").join("xray.exe"));
    if let Some(app) = app {
        if let Ok(data) = app.path().app_data_dir() {
            candidates.push(data.join("bin").join("xray.exe"));
            candidates.push(data.join("xray.exe"));
        }
    }
    for path in candidates {
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("xray.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Extracts and parses a single `vless://` or `vmess://` link matching
/// `expected` (`VpsMode::Vless` or `VpsMode::Vmess`).
pub fn parse_link(expected: VpsMode, text: &str) -> Result<ParsedLink, String> {
    if text.len() > MAX_LINK_LEN {
        return Err("file atau tautan konfigurasi terlalu besar".into());
    }
    let expected_scheme = match expected {
        VpsMode::Vless => "vless://",
        VpsMode::Vmess => "vmess://",
        _ => return Err("mode ini bukan VLESS/VMess".into()),
    };
    let line = extract_single_line(text, expected_scheme)?;
    match expected {
        VpsMode::Vless => parse_vless(&line),
        VpsMode::Vmess => parse_vmess(&line),
        _ => Err("mode ini bukan VLESS/VMess".into()),
    }
}

fn extract_single_line(text: &str, expected_scheme: &str) -> Result<String, String> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("//"))
        .collect();
    if lines.is_empty() {
        return Err(format!(
            "tautan {} wajib diisi",
            expected_scheme.trim_end_matches("://").to_uppercase()
        ));
    }
    if lines.len() > 1 {
        return Err(format!(
            "sertakan tepat satu tautan {}",
            expected_scheme.trim_end_matches("://").to_uppercase()
        ));
    }
    let line = lines[0];
    if line.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("tautan mengandung spasi atau karakter kontrol yang tidak valid".into());
    }
    let lower = line.to_ascii_lowercase();
    if !lower.starts_with(expected_scheme) {
        return Err(format!(
            "tautan harus diawali {}",
            expected_scheme
        ));
    }
    Ok(line.to_string())
}

struct Endpoint {
    id: String,
    server: String,
    display_host: String,
    port: u16,
    query: HashMap<String, String>,
    name: String,
}

fn parse_uri_endpoint(raw: &str, scheme: &str) -> Result<Endpoint, String> {
    let rest = &raw[scheme.len()..];
    let (before_frag, frag) = match rest.split_once('#') {
        Some((a, b)) => (a, percent_decode(b)),
        None => (rest, String::new()),
    };
    let (authority, query_str) = match before_frag.split_once('?') {
        Some((a, b)) => (a, b),
        None => (before_frag, ""),
    };
    let Some((raw_id, host_port)) = authority.rsplit_once('@') else {
        return Err("format tautan tidak valid (user@host:port tidak ditemukan)".into());
    };
    let id = percent_decode(raw_id).trim().to_string();
    validate_user_id(&id)?;
    let (server, display_host, port) = split_host_port(host_port)?;
    let query = parse_query(query_str)?;
    let name = sanitize_name(&frag);
    Ok(Endpoint { id, server, display_host, port, query, name })
}

const USER_ID_HINT: &str = "UUID pada tautan tidak valid atau masih placeholder; salin UUID asli dari config server (format xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx)";

fn is_uuid(s: &str) -> bool {
    (s.len() == 36
        && s.char_indices().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        }))
        || (s.len() == 32 && s.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Menolak UUID placeholder (`UUID`, `your-uuid`, `xxxx-...`) supaya tautan
/// template tidak lolos lalu gagal samar di server. Xray juga menerima ID teks
/// bebas 1-30 byte (dipetakan ke UUIDv5), jadi itu tetap diizinkan.
fn validate_user_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(USER_ID_HINT.into());
    }
    if is_uuid(id) {
        return Ok(());
    }
    let low = id.to_ascii_lowercase();
    let bare = low.trim_matches(|c| matches!(c, '<' | '>' | '{' | '}' | '[' | ']'));
    let placeholder = matches!(
        bare,
        "uuid" | "your-uuid" | "your_uuid" | "youruuid" | "uuid-here" | "id" | "userid" | "user-id" | "user_id"
    ) || (bare.contains('x') && bare.chars().all(|c| c == 'x' || c == '-'));
    if placeholder || id.len() > 30 {
        return Err(USER_ID_HINT.into());
    }
    Ok(())
}

/// Ringkas output error xray.exe: buang banner versi, ambil penyebab terdalam
/// (bagian setelah ` > ` terakhir) supaya tidak terpotong di UI.
pub fn summarize_error(output: &str) -> String {
    let lines: Vec<&str> = output.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let line = lines
        .iter()
        .rev()
        .find(|l| {
            let low = l.to_ascii_lowercase();
            low.contains("failed") || low.contains("error")
        })
        .or(lines.last())
        .copied()
        .unwrap_or("");
    let cause = line.rsplit(" > ").next().unwrap_or(line).trim();
    let cause = cause.strip_prefix("common/errors: ").unwrap_or(cause);
    let low = cause.to_ascii_lowercase();
    let hint = if low.contains("address already in use") || low.contains("only one usage of each socket address") {
        "port SOCKS lokal sudah dipakai aplikasi lain"
    } else if low.contains("has been removed") || low.contains("deprecated") {
        "format konfigurasi tidak cocok dengan versi xray.exe"
    } else {
        ""
    };
    let out = match (hint.is_empty(), cause.is_empty()) {
        (_, true) => String::new(),
        (true, false) => format!("Xray: {cause}"),
        (false, false) => format!("Xray: {hint} ({cause})"),
    };
    out.chars().take(300).collect()
}

fn split_host_port(host_port: &str) -> Result<(String, String, u16), String> {
    let (server, display_host, port_str) = if let Some(rest) = host_port.strip_prefix('[') {
        let Some((ipv6, after)) = rest.split_once(']') else {
            return Err("alamat IPv6 pada tautan tidak valid".into());
        };
        let Some(port_s) = after.strip_prefix(':') else {
            return Err("port server pada tautan tidak ditemukan".into());
        };
        if ipv6.is_empty() || !ipv6.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.') {
            return Err("alamat IPv6 pada tautan tidak valid".into());
        }
        (ipv6.to_ascii_lowercase(), format!("[{}]", ipv6.to_ascii_lowercase()), port_s)
    } else {
        let Some((h, port_s)) = host_port.rsplit_once(':') else {
            return Err("port server pada tautan tidak ditemukan".into());
        };
        let host = h.trim().to_ascii_lowercase();
        if !valid_server_host(&host) {
            return Err("host server pada tautan tidak valid".into());
        }
        (host.clone(), host, port_s)
    };
    let port: u16 = port_str
        .parse::<u16>()
        .ok()
        .filter(|p| *p > 0)
        .ok_or_else(|| "port server harus 1-65535".to_string())?;
    Ok((server, display_host, port))
}

fn valid_server_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 255
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn parse_query(query_str: &str) -> Result<HashMap<String, String>, String> {
    let mut map = HashMap::new();
    if query_str.is_empty() {
        return Ok(map);
    }
    for pair in query_str.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (percent_decode(k), percent_decode(v)),
            None => (percent_decode(pair), String::new()),
        };
        let key = k.trim().to_string();
        if key.is_empty() {
            continue;
        }
        if map.insert(key.clone(), v.trim().to_string()).is_some() {
            return Err(format!("parameter '{key}' duplikat pada tautan"));
        }
    }
    Ok(map)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn sanitize_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(60)
        .collect()
}

/// Decodes standard or URL-safe Base64 (with or without `=` padding).
fn decode_b64_flexible(input: &str) -> Option<Vec<u8>> {
    let cleaned: String = input
        .trim()
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            other => other,
        })
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    crate::secrets::b64_decode(&cleaned)
}

fn parse_vless(raw: &str) -> Result<ParsedLink, String> {
    let ep = parse_uri_endpoint(raw, "vless://")?;
    let enc = ep
        .query
        .get("encryption")
        .map(|s| s.as_str())
        .unwrap_or("none");
    if !enc.is_empty() && enc != "none" {
        return Err(format!("enkripsi VLESS '{enc}' belum didukung (gunakan 'none')"));
    }
    let flow = ep.query.get("flow").map(|s| s.as_str()).unwrap_or("");
    if !ALLOWED_FLOWS.contains(&flow) {
        return Err(format!("flow VLESS '{flow}' tidak didukung"));
    }
    let stream = build_stream_settings(&ep.server, &ep.query)?;
    if !flow.is_empty() {
        let sec = stream.get("security").and_then(Value::as_str).unwrap_or("none");
        if sec != "tls" && sec != "reality" {
            return Err("flow XTLS VLESS membutuhkan security TLS atau REALITY".into());
        }
    }
    // Xray 26+ menghapus `settings.vnext`; server + user ditulis flat di `settings`.
    let mut user = Map::new();
    user.insert("address".into(), Value::String(ep.server.clone()));
    user.insert("port".into(), Value::from(ep.port));
    user.insert("id".into(), Value::String(ep.id));
    user.insert("encryption".into(), Value::String("none".into()));
    if !flow.is_empty() {
        user.insert("flow".into(), Value::String(flow.to_string()));
    }
    let outbound = json!({
        "protocol": "vless",
        "settings": Value::Object(user),
        "streamSettings": stream
    });
    Ok(ParsedLink {
        mode: VpsMode::Vless,
        server: ep.server,
        display_host: ep.display_host,
        port: ep.port,
        name: ep.name,
        raw: raw.to_string(),
        outbound,
    })
}

fn parse_vmess(raw: &str) -> Result<ParsedLink, String> {
    let payload = &raw["vmess://".len()..];
    // Standard URI style: `vmess://uuid@host:port?...#name`
    if payload.contains('@') {
        let before_q = payload.split(['?', '#']).next().unwrap_or("");
        if before_q.contains(':') {
            if before_q.contains("=") {
                // Shadowrocket style `vmess://method:uuid@host:port` is non-v2rayN
                return Err(
                    "format VMess Shadowrocket belum didukung; gunakan tautan format v2rayN atau URI standar"
                        .into(),
                );
            }
            return parse_vmess_uri(raw);
        }
    }
    parse_vmess_v2rayn(raw, payload)
}

fn parse_vmess_uri(raw: &str) -> Result<ParsedLink, String> {
    let ep = parse_uri_endpoint(raw, "vmess://")?;
    let cipher = ep
        .query
        .get("encryption")
        .or_else(|| ep.query.get("scy"))
        .or_else(|| ep.query.get("cipher"))
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "auto".into());
    if !ALLOWED_CIPHERS.contains(&cipher.as_str()) {
        return Err(format!("cipher VMess '{cipher}' tidak didukung"));
    }
    let alter_id: u16 = match ep.query.get("alterId").or_else(|| ep.query.get("aid")) {
        Some(v) if !v.is_empty() => v.parse::<u16>().map_err(|_| "alterId VMess tidak valid".to_string())?,
        _ => 0,
    };
    let stream = build_stream_settings(&ep.server, &ep.query)?;
    let outbound = build_vmess_outbound(&ep.server, ep.port, &ep.id, alter_id, &cipher, stream);
    Ok(ParsedLink {
        mode: VpsMode::Vmess,
        server: ep.server,
        display_host: ep.display_host,
        port: ep.port,
        name: ep.name,
        raw: raw.to_string(),
        outbound,
    })
}

fn parse_vmess_v2rayn(raw: &str, encoded: &str) -> Result<ParsedLink, String> {
    // Strip optional `#remark` suffix attached to some base64 vmess links.
    let (b64_part, frag_override) = match encoded.split_once('#') {
        Some((b, f)) => (b, Some(percent_decode(f))),
        None => (encoded, None),
    };
    let decoded = decode_b64_flexible(b64_part)
        .ok_or_else(|| "tautan VMess tidak valid (base64 tidak terbaca)".to_string())?;
    let text = String::from_utf8(decoded)
        .map_err(|_| "tautan VMess tidak valid (bukan UTF-8)".to_string())?;
    if !text.trim_start().starts_with('{') {
        return Err(
            "format VMess Shadowrocket/Quantumult belum didukung; salin tautan format v2rayN"
                .into(),
        );
    }
    let obj: Map<String, Value> = serde_json::from_str(&text)
        .map_err(|_| "tautan VMess tidak valid (JSON v2rayN rusak)".to_string())?;

    let str_field = |key: &str| -> String {
        match obj.get(key) {
            Some(Value::String(s)) => s.trim().to_string(),
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        }
    };

    let raw_add = str_field("add");
    let raw_port = str_field("port");
    if raw_add.is_empty() || raw_port.is_empty() {
        return Err("server atau port VMess tidak valid".into());
    }
    let host_port = if raw_add.contains(':') && !raw_add.starts_with('[') {
        format!("[{raw_add}]:{raw_port}")
    } else {
        format!("{raw_add}:{raw_port}")
    };
    let (server, display_host, port) = split_host_port(&host_port)?;

    let id = str_field("id");
    validate_user_id(&id)?;
    let aid_str = str_field("aid");
    let alter_id: u16 = if aid_str.is_empty() {
        0
    } else {
        aid_str.parse::<u16>().map_err(|_| "alterId VMess tidak valid".to_string())?
    };

    let mut cipher = str_field("scy").to_ascii_lowercase();
    if cipher.is_empty() {
        cipher = str_field("cipher").to_ascii_lowercase();
    }
    if cipher.is_empty() {
        cipher = "auto".into();
    }
    if !ALLOWED_CIPHERS.contains(&cipher.as_str()) {
        return Err(format!("cipher VMess '{cipher}' tidak didukung"));
    }

    let mut q: HashMap<String, String> = HashMap::new();
    let net = str_field("net");
    if !net.is_empty() {
        q.insert("type".into(), net.clone());
    }
    let header_type = str_field("type");
    if !header_type.is_empty() {
        if net.eq_ignore_ascii_case("grpc") || net.eq_ignore_ascii_case("gun") {
            q.insert("mode".into(), header_type);
        } else if net.eq_ignore_ascii_case("xhttp") || net.eq_ignore_ascii_case("splithttp") {
            q.insert("mode".into(), header_type);
        } else {
            q.insert("headerType".into(), header_type);
        }
    }
    let host = str_field("host");
    if !host.is_empty() {
        q.insert("host".into(), host);
    }
    let path = str_field("path");
    if !path.is_empty() {
        if net.eq_ignore_ascii_case("grpc") || net.eq_ignore_ascii_case("gun") {
            q.insert("serviceName".into(), path);
        } else {
            q.insert("path".into(), path);
        }
    }
    let tls = str_field("tls");
    if !tls.is_empty() {
        q.insert("security".into(), tls);
    }
    for (src, dst) in [
        ("sni", "sni"),
        ("alpn", "alpn"),
        ("fp", "fp"),
        ("pbk", "pbk"),
        ("sid", "sid"),
        ("spx", "spx"),
        ("pcs", "pcs"),
    ] {
        let v = str_field(src);
        if !v.is_empty() {
            q.insert(dst.into(), v);
        }
    }

    let stream = build_stream_settings(&server, &q)?;
    let outbound = build_vmess_outbound(&server, port, &id, alter_id, &cipher, stream);
    let ps = frag_override.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| str_field("ps"));
    Ok(ParsedLink {
        mode: VpsMode::Vmess,
        server,
        display_host,
        port,
        name: sanitize_name(&ps),
        raw: raw.to_string(),
        outbound,
    })
}

fn build_vmess_outbound(
    server: &str,
    port: u16,
    id: &str,
    alter_id: u16,
    cipher: &str,
    stream: Value,
) -> Value {
    json!({
        "protocol": "vmess",
        // Xray 26+ menghapus `settings.vnext`; server + user ditulis flat di `settings`.
        "settings": {
            "address": server,
            "port": port,
            "id": id,
            "alterId": alter_id,
            "security": cipher
        },
        "streamSettings": stream
    })
}

fn split_csv(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn build_stream_settings(server: &str, q: &HashMap<String, String>) -> Result<Value, String> {
    let get = |k: &str| -> &str { q.get(k).map(String::as_str).unwrap_or("") };

    let raw_type = get("type").to_ascii_lowercase();
    let network = match raw_type.as_str() {
        "" | "tcp" | "raw" => "tcp",
        "ws" | "websocket" => "ws",
        "grpc" | "gun" => "grpc",
        "httpupgrade" => "httpupgrade",
        "xhttp" | "splithttp" => "xhttp",
        "http" | "h2" | "quic" | "kcp" | "mkcp" => {
            return Err(format!(
                "transport '{raw_type}' sudah tidak didukung Xray terbaru; gunakan TCP, WS, gRPC, HTTPUpgrade, atau XHTTP"
            ));
        }
        other => return Err(format!("transport '{other}' tidak didukung")),
    };

    let mut stream = Map::new();
    stream.insert("network".into(), Value::String(network.into()));

    let host = get("host");
    let path = get("path");

    match network {
        "tcp" => {
            let header_type = get("headerType").to_ascii_lowercase();
            match header_type.as_str() {
                "" | "none" => {}
                "http" => {
                    let paths = if path.is_empty() {
                        vec!["/".to_string()]
                    } else {
                        split_csv(path)
                    };
                    let mut req = Map::new();
                    req.insert("path".into(), json!(paths));
                    let hosts = split_csv(host);
                    if !hosts.is_empty() {
                        req.insert("headers".into(), json!({ "Host": hosts }));
                    }
                    stream.insert(
                        "tcpSettings".into(),
                        json!({
                            "header": {
                                "type": "http",
                                "request": Value::Object(req)
                            }
                        }),
                    );
                }
                other => return Err(format!("header TCP '{other}' belum didukung")),
            }
        }
        "ws" => {
            let mut ws = Map::new();
            ws.insert(
                "path".into(),
                Value::String(if path.is_empty() { "/".into() } else { path.to_string() }),
            );
            if !host.is_empty() {
                ws.insert("host".into(), Value::String(host.to_string()));
            }
            stream.insert("wsSettings".into(), Value::Object(ws));
        }
        "grpc" => {
            let svc = if !get("serviceName").is_empty() {
                get("serviceName")
            } else {
                path
            };
            let multi = get("mode").eq_ignore_ascii_case("multi");
            stream.insert(
                "grpcSettings".into(),
                json!({
                    "serviceName": svc,
                    "multiMode": multi
                }),
            );
        }
        "httpupgrade" => {
            let mut hu = Map::new();
            hu.insert(
                "path".into(),
                Value::String(if path.is_empty() { "/".into() } else { path.to_string() }),
            );
            if !host.is_empty() {
                hu.insert("host".into(), Value::String(host.to_string()));
            }
            stream.insert("httpupgradeSettings".into(), Value::Object(hu));
        }
        "xhttp" => {
            let mode = get("mode");
            if !ALLOWED_XHTTP_MODES.contains(&mode) {
                return Err(format!("mode XHTTP '{mode}' tidak didukung"));
            }
            let mut xh = Map::new();
            xh.insert(
                "path".into(),
                Value::String(if path.is_empty() { "/".into() } else { path.to_string() }),
            );
            if !host.is_empty() {
                xh.insert("host".into(), Value::String(host.to_string()));
            }
            if !mode.is_empty() {
                xh.insert("mode".into(), Value::String(mode.to_string()));
            }
            stream.insert("xhttpSettings".into(), Value::Object(xh));
        }
        _ => {}
    }

    let raw_sec = get("security").to_ascii_lowercase();
    let security = match raw_sec.as_str() {
        "" | "none" => "none",
        "tls" | "ssl" => "tls",
        "reality" => "reality",
        other => return Err(format!("keamanan '{other}' tidak didukung")),
    };
    stream.insert("security".into(), Value::String(security.into()));

    let sni = if !get("sni").is_empty() {
        get("sni")
    } else if !get("peer").is_empty() {
        get("peer")
    } else if !host.is_empty() {
        host
    } else {
        server
    };
    let fp = get("fp");
    if !ALLOWED_FINGERPRINTS.contains(&fp) {
        return Err(format!("fingerprint TLS '{fp}' tidak didukung"));
    }

    match security {
        "tls" => {
            let mut tls = Map::new();
            if !sni.is_empty() {
                tls.insert("serverName".into(), Value::String(sni.to_string()));
            }
            let alpn = split_csv(get("alpn"));
            if !alpn.is_empty() {
                tls.insert("alpn".into(), json!(alpn));
            }
            if !fp.is_empty() {
                tls.insert("fingerprint".into(), Value::String(fp.to_string()));
            }
            let pcs = if !get("pcs").is_empty() {
                get("pcs")
            } else {
                get("pinnedPeerCertSha256")
            };
            if !pcs.is_empty() {
                tls.insert("pinnedPeerCertSha256".into(), Value::String(pcs.to_string()));
            }
            if matches!(get("allowInsecure"), "1" | "true") || matches!(get("insecure"), "1" | "true") {
                tls.insert("allowInsecure".into(), Value::Bool(true));
            }
            stream.insert("tlsSettings".into(), Value::Object(tls));
        }
        "reality" => {
            if matches!(network, "ws" | "httpupgrade") {
                return Err(format!("REALITY tidak bisa dipakai bersama transport {network}"));
            }
            let pbk = get("pbk");
            if pbk.len() != 43
                || !pbk
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err("publicKey REALITY (pbk) tidak valid".into());
            }
            let sid = get("sid");
            if sid.len() > 16 || !sid.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("shortId REALITY (sid) harus heksadesimal maksimal 16 karakter".into());
            }
            let mut reality = Map::new();
            reality.insert("serverName".into(), Value::String(sni.to_string()));
            reality.insert(
                "fingerprint".into(),
                Value::String(if fp.is_empty() { "chrome".into() } else { fp.to_string() }),
            );
            reality.insert("publicKey".into(), Value::String(pbk.to_string()));
            reality.insert("shortId".into(), Value::String(sid.to_string()));
            let spx = get("spx");
            if !spx.is_empty() {
                reality.insert("spiderX".into(), Value::String(spx.to_string()));
            }
            stream.insert("realitySettings".into(), Value::Object(reality));
        }
        _ => {}
    }

    Ok(Value::Object(stream))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vless_reality_vision_link() {
        let pbk = "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789_-AbCdE";
        let link = format!(
            "vless://11111111-2222-3333-4444-555555555555@sg.example.com:443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.microsoft.com&fp=chrome&pbk={pbk}&sid=1a2b&type=tcp#SG%20Reality"
        );
        let parsed = parse_link(VpsMode::Vless, &link).unwrap();
        assert_eq!(parsed.mode, VpsMode::Vless);
        assert_eq!(parsed.server, "sg.example.com");
        assert_eq!(parsed.port, 443);
        assert_eq!(parsed.name, "SG Reality");

        let cfg = parsed.build_config(20801);
        assert_eq!(cfg["inbounds"][0]["port"], 20801);
        assert_eq!(cfg["inbounds"][0]["protocol"], "socks");
        assert_eq!(cfg["outbounds"][0]["protocol"], "vless");
        assert_eq!(
            cfg["outbounds"][0]["settings"]["flow"],
            "xtls-rprx-vision"
        );
        assert_eq!(cfg["outbounds"][0]["streamSettings"]["security"], "reality");
        assert_eq!(
            cfg["outbounds"][0]["streamSettings"]["realitySettings"]["publicKey"],
            pbk
        );
        assert_eq!(
            cfg["outbounds"][0]["streamSettings"]["realitySettings"]["serverName"],
            "www.microsoft.com"
        );
    }

    #[test]
    fn parses_vless_ws_tls_and_xhttp() {
        let ws_link = "vless://uuid-123@198.51.100.8:8443?type=ws&security=tls&host=cdn.example.com&path=%2Fchat&alpn=h2%2Chttp%2F1.1&fp=firefox#WS-Node";
        let parsed = parse_link(VpsMode::Vless, ws_link).unwrap();
        let cfg = parsed.build_config(10808);
        assert_eq!(cfg["outbounds"][0]["streamSettings"]["network"], "ws");
        assert_eq!(cfg["outbounds"][0]["streamSettings"]["wsSettings"]["path"], "/chat");
        assert_eq!(
            cfg["outbounds"][0]["streamSettings"]["wsSettings"]["host"],
            "cdn.example.com"
        );
        assert_eq!(
            cfg["outbounds"][0]["streamSettings"]["tlsSettings"]["alpn"],
            json!(["h2", "http/1.1"])
        );

        let xhttp_link = "vless://uuid-456@[2001:db8::1]:443?type=xhttp&mode=packet-up&security=tls&sni=edge.example.com&path=%2Fx#IPv6";
        let parsed6 = parse_link(VpsMode::Vless, xhttp_link).unwrap();
        assert_eq!(parsed6.server, "2001:db8::1");
        assert_eq!(parsed6.display_host, "[2001:db8::1]");
        let cfg6 = parsed6.build_config(10809);
        assert_eq!(cfg6["outbounds"][0]["streamSettings"]["network"], "xhttp");
        assert_eq!(
            cfg6["outbounds"][0]["streamSettings"]["xhttpSettings"]["mode"],
            "packet-up"
        );
    }

    #[test]
    fn parses_vmess_v2rayn_base64_and_uri() {
        let v2rayn_json = json!({
            "v": "2",
            "ps": "Tokyo VMess",
            "add": "jp.example.com",
            "port": "443",
            "id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "aid": "0",
            "scy": "chacha20-poly1305",
            "net": "ws",
            "type": "none",
            "host": "ws.jp.example.com",
            "path": "/vmess",
            "tls": "tls",
            "sni": "ws.jp.example.com",
            "fp": "chrome"
        });
        let b64 = crate::secrets::b64_encode(v2rayn_json.to_string().as_bytes());
        // Strip padding to verify unpadded URL-safe/standard base64 tolerance too.
        let unpadded = b64.trim_end_matches('=');
        let link = format!("vmess://{unpadded}");

        let parsed = parse_link(VpsMode::Vmess, &link).unwrap();
        assert_eq!(parsed.mode, VpsMode::Vmess);
        assert_eq!(parsed.name, "Tokyo VMess");
        assert_eq!(parsed.server, "jp.example.com");
        assert_eq!(parsed.port, 443);

        let cfg = parsed.build_config(30001);
        assert_eq!(cfg["outbounds"][0]["protocol"], "vmess");
        assert_eq!(
            cfg["outbounds"][0]["settings"]["security"],
            "chacha20-poly1305"
        );
        assert_eq!(cfg["outbounds"][0]["streamSettings"]["network"], "ws");
        assert_eq!(cfg["outbounds"][0]["streamSettings"]["security"], "tls");

        let uri = "vmess://aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee@us.example.com:2053?type=grpc&serviceName=gun1&mode=multi&security=tls#US-gRPC";
        let parsed_uri = parse_link(VpsMode::Vmess, uri).unwrap();
        assert_eq!(parsed_uri.name, "US-gRPC");
        let cfg_uri = parsed_uri.build_config(30002);
        assert_eq!(cfg_uri["outbounds"][0]["streamSettings"]["network"], "grpc");
        assert_eq!(
            cfg_uri["outbounds"][0]["streamSettings"]["grpcSettings"]["multiMode"],
            true
        );
    }

    #[test]
    fn rejects_wrong_scheme_multiple_links_and_bad_reality() {
        assert!(parse_link(VpsMode::Vless, "vmess://abc").is_err());
        assert!(parse_link(
            VpsMode::Vless,
            "vless://u@a.com:443\nvless://u@b.com:443"
        )
        .is_err());
        // REALITY with invalid short public key
        assert!(parse_link(
            VpsMode::Vless,
            "vless://u@a.com:443?security=reality&pbk=short"
        )
        .is_err());
    }

    #[test]
    fn rejects_placeholder_uuid_but_keeps_real_and_custom_ids() {
        for bad in ["UUID", "<uuid>", "your-uuid", "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"] {
            let link = format!("vless://{bad}@a.com:443?security=none#x");
            let err = parse_link(VpsMode::Vless, &link).unwrap_err();
            assert!(err.contains("UUID"), "{bad}: {err}");
        }
        assert!(parse_link(
            VpsMode::Vless,
            "vless://6273e582-b153-49f1-9c5d-5007fdbbb6b8@a.com:443?security=none"
        )
        .is_ok());
        // Xray custom text id (1-30 bytes) stays accepted.
        assert!(parse_link(VpsMode::Vless, "vless://my-node-1@a.com:443?security=none").is_ok());
        assert!(parse_link(VpsMode::Vmess, "vmess://UUID@a.com:443?security=none").is_err());
    }

    #[test]
    fn summarizes_xray_error_without_banner() {
        let out = "Xray 26.12.22 (Xray, Penetrates Everything.) cb0b20e (go1.27.5 windows/amd64)\n\
                   A unified platform for anti-censorship.\n\
                   2026/12/24 15:30:41 [Info] infra/conf/serial: Reading config: &{Name:stdin: Format:json}\n\
                   Failed to start: main: failed to load config files: [stdin:] > infra/conf: failed to build outbound config with tag  > infra/conf: failed to build outbound handler for protocol vless > common/errors: The feature VLESS outbound \"settings.vnext\" has been removed\n";
        let s = summarize_error(out);
        assert!(s.starts_with("Xray: format konfigurasi tidak cocok"), "{s}");
        assert!(s.contains("settings.vnext"));
        assert!(!s.contains("unified platform"));
        assert_eq!(summarize_error(""), "");
    }
}
