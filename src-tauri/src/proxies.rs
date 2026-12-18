//! Proxy pool — the Rust counterpart of `proxies.ts` / `poolProbe.ts`.
//!
//! What is here: entries (host/port/scheme/credentials/country), `pool.json`
//! persistence, bulk import (`host:port:skema:user:pass:negara`), assigning an
//! entry to an account (hold), locking an entry to one account, and probing an
//! entry for its exit IP/country/latency.
//!
//! Password storage: `plain:<base64>` for now. The Electron version seals it
//! with DPAPI (`safeStorage`); that arrives with the credentials hardening step.
//! The password never reaches the UI: `ProxyView` only says whether credentials
//! are set.

use crate::proxy::{Kind, Upstream};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scheme {
    Http,
    Https,
    Socks5,
}

impl Scheme {
    fn kind(self) -> Kind {
        match self {
            Scheme::Socks5 => Kind::Socks5,
            // An HTTPS proxy is reached with a CONNECT tunnel as well.
            Scheme::Http | Scheme::Https => Kind::Http,
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "http" => Some(Scheme::Http),
            "https" => Some(Scheme::Https),
            "socks5" => Some(Scheme::Socks5),
            _ => None,
        }
    }
}

/// Pool status, same ids as Electron (the UI styles `s-<status>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Free to pick.
    Bebas,
    /// Currently held by an account.
    Dipegang,
    /// Three failed probes in a row.
    Mati,
    /// The proxy works but exits through another country than its tag.
    TagSalah,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Probe {
    pub ip_keluar: Option<String>,
    pub negara_keluar: Option<String>,
    pub latency_ms: Option<u64>,
    /// ISO timestamp of the probe.
    pub waktu: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxyEntry {
    pub id: String,
    pub host: String,
    pub port: u16,
    pub skema: Scheme,
    pub user: String,
    /// `plain:<base64>`; never sent to the renderer.
    pub pass_enc: Option<String>,
    /// ISO 3166-1 alpha-2, upper case; empty when unknown.
    pub negara: String,
    /// True when the tag came from a probe, so it follows what the proxy exits through.
    pub negara_otomatis: bool,
    pub status: Status,
    /// Account ids that used this entry (kept like Electron's `dipakai_oleh`).
    pub dipakai_oleh: Vec<String>,
    /// Account currently connected through this entry.
    pub dipakai: Option<String>,
    pub probe_terakhir: Option<Probe>,
    /// Consecutive failed probes; the entry dies at 3.
    pub gagal_berturut: u32,
    pub gagal_terakhir: Option<String>,
    pub gagal_cause: Option<String>,
    /// The proxy answered but the exit country could not be verified.
    pub negara_belum_terverifikasi: bool,
    /// Account this entry is locked to (it is never offered to another one).
    pub lock_at: Option<String>,
    /// When the lock was turned on (ISO).
    pub lock_waktu: Option<String>,
}

impl Default for ProxyEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            host: String::new(),
            port: 0,
            skema: Scheme::Http,
            user: String::new(),
            pass_enc: None,
            negara: String::new(),
            negara_otomatis: false,
            status: Status::Bebas,
            dipakai_oleh: Vec::new(),
            dipakai: None,
            probe_terakhir: None,
            gagal_berturut: 0,
            gagal_terakhir: None,
            gagal_cause: None,
            negara_belum_terverifikasi: false,
            lock_at: None,
            lock_waktu: None,
        }
    }
}

/// Entry as seen by the renderer: no credentials.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyView {
    pub id: String,
    pub host: String,
    pub port: u16,
    pub skema: Scheme,
    pub negara: String,
    pub negara_otomatis: bool,
    pub status: Status,
    pub dipakai_oleh: Vec<String>,
    pub dipakai: Option<String>,
    pub probe_terakhir: Option<Probe>,
    pub gagal_berturut: u32,
    pub gagal_terakhir: Option<String>,
    pub gagal_cause: Option<String>,
    pub negara_belum_terverifikasi: bool,
    pub lock_at: Option<String>,
    pub lock_waktu: Option<String>,
    /// Credentials are configured (the password itself never leaves the core).
    pub ber_kredensial: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyInput {
    pub host: String,
    pub port: u16,
    pub skema: Scheme,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub pass: String,
    #[serde(default)]
    pub negara: String,
}

/// Fields the poll table may edit. `None` means "leave as is".
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxyPatch {
    /// New country tag; empty + `auto` hands the tag back to probing.
    pub negara: Option<String>,
    pub auto: Option<bool>,
    /// Remember this entry for the account it is used by (lock).
    pub histeresis: Option<bool>,
}

/// One line of the bulk import.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub added: Vec<ProxyView>,
    pub duplicates: Vec<ImportIssue>,
    pub rejected: Vec<ImportIssue>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportIssue {
    /// 1-based line number in the pasted text.
    pub line: usize,
    pub host: String,
    pub port: u16,
    pub reason: String,
}

pub struct ProxyStore {
    file: PathBuf,
    entries: Vec<ProxyEntry>,
}

impl ProxyStore {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("pool.json");
        let entries = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<ProxyEntry>>(&text).ok())
            .unwrap_or_default();
        Self { file, entries }
    }

    fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&self.file, serde_json::to_string_pretty(&self.entries)?)
    }

    pub fn list_view(&self) -> Vec<ProxyView> {
        self.entries.iter().map(view).collect()
    }

    pub fn view(&self, id: &str) -> Option<ProxyView> {
        self.get(id).map(view)
    }

    pub fn get(&self, id: &str) -> Option<&ProxyEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn find_by_host_port(&self, host: &str, port: u16) -> Option<&ProxyEntry> {
        self.entries.iter().find(|e| e.host == host && e.port == port)
    }

    /// Adds an entry. Returns `None` when host:port already exists.
    pub fn add(&mut self, input: ProxyInput) -> std::io::Result<Option<ProxyEntry>> {
        let host = input.host.trim().to_lowercase();
        if host.is_empty() || self.find_by_host_port(&host, input.port).is_some() {
            return Ok(None);
        }
        let entry = self.new_entry(host, input.port, input.skema, input.user, &input.pass, &input.negara);
        self.entries.push(entry.clone());
        self.save()?;
        Ok(Some(entry))
    }

    fn new_entry(
        &self,
        host: String,
        port: u16,
        skema: Scheme,
        user: String,
        pass: &str,
        negara: &str,
    ) -> ProxyEntry {
        let negara = negara.trim().to_uppercase();
        ProxyEntry {
            id: crate::accounts::new_id(),
            host,
            port,
            skema,
            user,
            pass_enc: seal(pass),
            negara_otomatis: negara.is_empty(),
            negara,
            ..ProxyEntry::default()
        }
    }

    /// Bulk import, one `host:port:skema[:user[:pass]][:negara]` per line.
    pub fn import_text(&mut self, text: &str) -> std::io::Result<ImportReport> {
        let mut report = ImportReport { added: Vec::new(), duplicates: Vec::new(), rejected: Vec::new() };
        for (index, raw) in text.lines().enumerate() {
            let line = index + 1;
            let text = raw.trim();
            if text.is_empty() {
                continue;
            }
            match parse_line(text) {
                Err(reason) => report.rejected.push(ImportIssue { line, host: String::new(), port: 0, reason }),
                Ok(input) => {
                    let host = input.host.clone();
                    let port = input.port;
                    match self.add(input)? {
                        Some(entry) => report.added.push(view(&entry)),
                        None => report.duplicates.push(ImportIssue {
                            line,
                            host,
                            port,
                            reason: "host:port sudah ada di pool".into(),
                        }),
                    }
                }
            }
        }
        Ok(report)
    }

    /// Applies an edit from the pool table.
    pub fn update(&mut self, id: &str, patch: ProxyPatch) -> std::io::Result<Vec<ProxyView>> {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            if let Some(tag) = patch.negara {
                let tag = tag.trim().to_uppercase();
                entry.negara = tag;
                if let Some(auto) = patch.auto {
                    entry.negara_otomatis = auto;
                }
                entry.negara_belum_terverifikasi = false;
            }
            if let Some(lock) = patch.histeresis {
                if lock {
                    if let Some(account) = entry.dipakai.clone() {
                        entry.lock_at = Some(account);
                        entry.lock_waktu = Some(now_iso());
                    }
                } else {
                    entry.lock_at = None;
                    entry.lock_waktu = None;
                }
            }
        }
        self.save()?;
        Ok(self.list_view())
    }

    /// Removes an entry. Refuses while an account still holds or locks it.
    pub fn remove(&mut self, id: &str) -> std::io::Result<Result<(), &'static str>> {
        let Some(index) = self.entries.iter().position(|e| e.id == id) else {
            return Ok(Err("missing"));
        };
        let entry = &self.entries[index];
        if entry.lock_at.is_some() || entry.dipakai.is_some() || !entry.dipakai_oleh.is_empty() {
            return Ok(Err("held"));
        }
        self.entries.remove(index);
        self.save()?;
        Ok(Ok(()))
    }

    /// Marks the entry as connected through by an account, following the account's
    /// choice: the entry it used before is freed, the new one is taken.
    pub fn assign(&mut self, proxy_id: &str, account_id: &str, lock: bool) -> std::io::Result<bool> {
        if self.get(proxy_id).is_none() {
            return Ok(false);
        }
        self.release_account_except(account_id, Some(proxy_id));
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == proxy_id) else {
            return Ok(false);
        };
        entry.dipakai = Some(account_id.to_string());
        if !entry.dipakai_oleh.iter().any(|a| a == account_id) {
            entry.dipakai_oleh.push(account_id.to_string());
        }
        if lock {
            entry.lock_at = Some(account_id.to_string());
            entry.lock_waktu = Some(now_iso());
        } else if entry.lock_at.as_deref() == Some(account_id) {
            // The lock is the account's: moving the account away releases it
            // instead of leaving it held by an account that no longer uses it.
            entry.lock_at = None;
            entry.lock_waktu = None;
        }
        self.save()?;
        Ok(true)
    }

    /// Whether the entry may be given to `account_id`: nobody else uses or locks it.
    pub fn available_for(&self, proxy_id: &str, account_id: &str) -> bool {
        let Some(entry) = self.get(proxy_id) else {
            return false;
        };
        let locked_elsewhere = entry.lock_at.as_deref().is_some_and(|a| a != account_id);
        let used_by_other = entry
            .dipakai_oleh
            .iter()
            .any(|a| a != account_id);
        !locked_elsewhere && !used_by_other
    }

    /// Drops an account's hold and lock from every entry.
    pub fn release_account(&mut self, account_id: &str) -> std::io::Result<()> {
        self.release_account_except(account_id, None);
        self.save()
    }

    /// Drops an account's hold and lock from every entry except `keep`.
    pub fn release_account_except(&mut self, account_id: &str, keep: Option<&str>) {
        for entry in &mut self.entries {
            if Some(entry.id.as_str()) == keep {
                continue;
            }
            if entry.dipakai.as_deref() == Some(account_id) || entry.dipakai_oleh.iter().any(|a| a == account_id) {
                entry.dipakai_oleh.retain(|a| a != account_id);
                if entry.dipakai.as_deref() == Some(account_id) {
                    entry.dipakai = None;
                }
            }
            if entry.lock_at.as_deref() == Some(account_id) {
                entry.lock_at = None;
                entry.lock_waktu = None;
            }
        }
    }

    /// The upstream connection parameters for an entry, password decrypted.
    pub fn upstream(&self, id: &str) -> Option<Upstream> {
        let entry = self.get(id)?;
        Some(entry.upstream())
    }

    /// Records a successful probe (or a successful exit read while in use).
    pub fn record_alive(&mut self, id: &str, ip: &str, country: &str, latency_ms: u64) {
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) else {
            return;
        };
        let country = country.trim().to_uppercase();
        entry.probe_terakhir = Some(Probe {
            ip_keluar: (!ip.is_empty()).then(|| ip.to_string()),
            negara_keluar: (!country.is_empty()).then(|| country.clone()),
            latency_ms: Some(latency_ms),
            waktu: now_iso(),
        });
        entry.gagal_berturut = 0;
        entry.gagal_terakhir = None;
        entry.gagal_cause = None;

        // The tag follows the truth: an auto tag takes the country just seen,
        // an empty manual tag also becomes auto, a manual tag that disagrees is
        // flagged instead of being overwritten.
        let mut mismatch = false;
        if country.is_empty() {
            entry.negara_belum_terverifikasi = !entry.negara.is_empty();
        } else if entry.negara.is_empty() || entry.negara_otomatis {
            entry.negara = country;
            entry.negara_otomatis = true;
            entry.negara_belum_terverifikasi = false;
        } else if entry.negara == country {
            entry.negara_belum_terverifikasi = false;
        } else {
            entry.negara_belum_terverifikasi = false;
            mismatch = true;
        }
        let unverified = entry.negara_belum_terverifikasi;
        entry.status = if mismatch || unverified { Status::TagSalah } else { Status::Dipegang };
        let _ = self.save();
    }

    /// Records a failed probe; the entry dies after three in a row.
    pub fn record_failure(&mut self, id: &str, cause: &str) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.gagal_berturut += 1;
            entry.gagal_terakhir = Some(now_iso());
            entry.gagal_cause = Some(cause.to_string());
            entry.status = if entry.gagal_berturut >= 3 { Status::Mati } else { Status::Bebas };
        }
        let _ = self.save();
    }
}

impl ProxyEntry {
    fn upstream(&self) -> Upstream {
        Upstream {
            kind: self.skema.kind(),
            host: self.host.clone(),
            port: self.port,
            username: (!self.user.is_empty()).then(|| self.user.clone()),
            password: self.pass_enc.as_deref().and_then(unseal),
        }
    }
}

fn view(entry: &ProxyEntry) -> ProxyView {
    ProxyView {
        id: entry.id.clone(),
        host: entry.host.clone(),
        port: entry.port,
        skema: entry.skema,
        negara: entry.negara.clone(),
        negara_otomatis: entry.negara_otomatis,
        status: entry.status,
        dipakai_oleh: entry.dipakai_oleh.clone(),
        dipakai: entry.dipakai.clone(),
        probe_terakhir: entry.probe_terakhir.clone(),
        gagal_berturut: entry.gagal_berturut,
        gagal_terakhir: entry.gagal_terakhir.clone(),
        gagal_cause: entry.gagal_cause.clone(),
        negara_belum_terverifikasi: entry.negara_belum_terverifikasi,
        lock_at: entry.lock_at.clone(),
        lock_waktu: entry.lock_waktu.clone(),
        ber_kredensial: !entry.user.is_empty() || entry.pass_enc.is_some(),
    }
}

// ---------------------------------------------------------------------------
// Bulk import line
// ---------------------------------------------------------------------------

/// Parses one import line, following `parseLine` from the Electron version.
///
/// Accepted:
///   `socks5://host:port:user:pass[:negara]`, `http://...`, `https://...`
///   `host:port:skema[:user[:pass]][:negara]`
///
/// A two-letter trailing field is the country tag (pinned); without it the tag
/// is detected from the first probe. Credentials may not contain `:`.
fn parse_line(raw: &str) -> Result<ProxyInput, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err("baris kosong".into());
    }

    let lower = text.to_ascii_lowercase();
    let (scheme, rest) = if lower.starts_with("socks5://") {
        (Some(Scheme::Socks5), &text["socks5://".len()..])
    } else if lower.starts_with("http://") {
        (Some(Scheme::Http), &text["http://".len()..])
    } else if lower.starts_with("https://") {
        (Some(Scheme::Https), &text["https://".len()..])
    } else {
        (None, text)
    };

    let fields: Vec<&str> = rest.split(':').map(str::trim).collect();
    let minimum = if scheme.is_some() { 4 } else { 3 };
    if fields.len() < minimum {
        return Err(if scheme.is_some() {
            "format: skema://host:port:user:pass[:negara]".into()
        } else {
            "format: host:port:skema[:user[:pass]][:negara]".into()
        });
    }

    let host = fields[0].to_ascii_lowercase();
    let host_ok = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !host_ok {
        return Err("host tidak valid".into());
    }

    let port: u16 = match fields[1].parse() {
        Ok(0) | Err(_) => return Err("port harus 1-65535".into()),
        Ok(p) => p,
    };

    // With a scheme prefix, everything after host:port is user/pass[/negara].
    let mut rest = if let Some(s) = scheme {
        (s, &fields[2..])
    } else {
        let s = Scheme::parse(fields[2])
            .ok_or_else(|| "skema harus http, https, atau socks5".to_string())?;
        (s, &fields[3..])
    };

    let mut negara = String::new();
    if rest.1.len() >= 2 {
        if let Some(last) = rest.1.last() {
            if last.len() == 2 && last.chars().all(|c| c.is_ascii_alphabetic()) {
                negara = last.to_ascii_uppercase();
                rest.1 = &rest.1[..rest.1.len() - 1];
            }
        }
    }

    let user = rest.1.first().map(|s| s.to_string()).unwrap_or_default();
    let pass = rest.1.get(1).map(|s| s.to_string()).unwrap_or_default();

    Ok(ProxyInput { host, port, skema: rest.0, user, pass, negara })
}

// ---------------------------------------------------------------------------
// Probe
// ---------------------------------------------------------------------------

/// Reads the exit IP/country through an entry by asking `ipwho.is` over TLS
/// through the same CONNECT tunnel Muse will use. Returns (ip, country, ms).
pub async fn probe(upstream: &Upstream) -> Result<(String, String, u64), String> {
    let started = Instant::now();
    let answer = tokio::time::timeout(Duration::from_secs(20), read_exit(upstream)).await;
    let latency = started.elapsed().as_millis() as u64;
    match answer {
        Err(_) => Err("habis waktu (20 detik)".into()),
        Ok(Err(e)) => Err(e),
        Ok(Ok((ip, country))) => Ok((ip, country, latency)),
    }
}

async fn read_exit(upstream: &Upstream) -> Result<(String, String), String> {
    use tokio::io::AsyncReadExt;

    // Plain HTTP: the pool only needs the answer, and a CONNECT tunnel carries
    // it without a TLS stack. ipwho.is answers JSON on port 80 as well.
    let mut stream = upstream
        .connect("ipwho.is", 80)
        .await
        .map_err(|e| format!("proxy tidak menjawab: {e}"))?;
    stream
        .write_all(
            b"GET / HTTP/1.1\r\nHost: ipwho.is\r\nConnection: close\r\nAccept: application/json\r\nUser-Agent: musecore-probe\r\n\r\n",
        )
        .await
        .map_err(|e| format!("proxy menutup koneksi: {e}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .await
        .map_err(|e| format!("jawaban tidak terbaca: {e}"))?;
    let text = String::from_utf8_lossy(&raw);

    let head_end = text.find("\r\n\r\n").ok_or("jawaban bukan HTTP")?;
    let head = &text[..head_end];
    let status = head.lines().next().unwrap_or("");
    if !status.contains(" 200") {
        return Err(format!("ipwho.is membalas: {status}"));
    }

    let mut body = &text[head_end + 4..];
    if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        // Join chunk bodies (length line + chunk + CRLF), skipping the trailer.
        let mut joined = String::new();
        while let Some(nl) = body.find("\r\n") {
            let Ok(size) = usize::from_str_radix(body[..nl].trim(), 16) else {
                break;
            };
            if size == 0 || body.len() < nl + 2 + size {
                break;
            }
            joined.push_str(&body[nl + 2..nl + 2 + size]);
            body = &body[(nl + 2 + size + 2).min(body.len())..];
        }
        return finish_exit_json(&joined);
    }
    finish_exit_json(body)
}

fn finish_exit_json(body: &str) -> Result<(String, String), String> {
    let json: serde_json::Value =
        serde_json::from_str(body.trim()).map_err(|_| "jawaban bukan JSON".to_string())?;
    if json.get("success").and_then(|v| v.as_bool()) == Some(false) {
        let reason = json.get("message").and_then(|v| v.as_str()).unwrap_or("gagal");
        return Err(reason.to_string());
    }
    let ip = json
        .get("ip")
        .and_then(|v| v.as_str())
        .ok_or("IP keluar tidak ada")?
        .to_string();
    let country = json
        .get("country_code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok((ip, country))
}

fn now_iso() -> String {
    // Seconds resolution is enough for "when was it probed".
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, hh, mm, ss) = civil_from_unix(secs);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Unix seconds -> (year, month, day, h, m, s) in UTC (no chrono dependency).
fn civil_from_unix(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant's algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, (rem / 3600) as u32, (rem % 3600 / 60) as u32, (rem % 60) as u32)
}

/// `plain:<base64>`; empty password stores nothing.
fn seal(plain: &str) -> Option<String> {
    if plain.is_empty() {
        return None;
    }
    Some(format!("plain:{}", b64_encode(plain.as_bytes())))
}

fn unseal(stored: &str) -> Option<String> {
    let encoded = stored.strip_prefix("plain:")?;
    String::from_utf8(b64_decode(encoded)?).ok()
}

fn b64_encode(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn b64_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0;
    for c in input.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        } as u32;
        buffer = (buffer << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("musecore-pool-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn input(host: &str, port: u16) -> ProxyInput {
        ProxyInput {
            host: host.into(),
            port,
            skema: Scheme::Socks5,
            user: "user".into(),
            pass: "rahasia".into(),
            negara: "us".into(),
        }
    }

    #[test]
    fn password_roundtrips_and_view_hides_it() {
        let dir = temp_dir("roundtrip");
        let mut store = ProxyStore::load(&dir);
        let entry = store.add(input("1.2.3.4", 1080)).unwrap().unwrap();
        assert_eq!(store.upstream(&entry.id).unwrap().password.as_deref(), Some("rahasia"));

        let view = &store.list_view()[0];
        assert_eq!(view.negara, "US");
        assert!(!view.negara_otomatis);
        assert!(view.ber_kredensial);
        let json = serde_json::to_string(view).unwrap();
        assert!(!json.contains("rahasia"), "password must not reach the renderer");
    }

    #[test]
    fn duplicate_host_port_is_refused() {
        let dir = temp_dir("duplicate");
        let mut store = ProxyStore::load(&dir);
        assert!(store.add(input("1.2.3.4", 1080)).unwrap().is_some());
        assert!(store.add(input("1.2.3.4", 1080)).unwrap().is_none());
    }

    #[test]
    fn assign_moves_the_connection_between_proxies() {
        let dir = temp_dir("assign");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        let b = store.add(input("2.2.2.2", 1080)).unwrap().unwrap();
        store.assign(&a.id, "akun-1", false).unwrap();
        store.assign(&b.id, "akun-1", false).unwrap();
        assert_eq!(store.get(&a.id).unwrap().dipakai, None);
        assert!(store.get(&a.id).unwrap().dipakai_oleh.is_empty());
        assert_eq!(store.get(&b.id).unwrap().dipakai.as_deref(), Some("akun-1"));

        store.release_account("akun-1").unwrap();
        assert_eq!(store.get(&b.id).unwrap().dipakai, None);
    }

    #[test]
    fn entries_survive_reload() {
        let dir = temp_dir("reload");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("9.9.9.9", 8080)).unwrap().unwrap();
        drop(store);
        let reloaded = ProxyStore::load(&dir);
        assert_eq!(reloaded.get(&a.id).unwrap().port, 8080);
        assert_eq!(reloaded.upstream(&a.id).unwrap().password.as_deref(), Some("rahasia"));
    }

    #[test]
    fn lock_binds_the_entry_to_one_account() {
        let dir = temp_dir("lock");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        store.assign(&a.id, "akun-1", true).unwrap();
        assert_eq!(store.get(&a.id).unwrap().lock_at.as_deref(), Some("akun-1"));
        assert!(!store.available_for(&a.id, "akun-2"));
        assert!(store.available_for(&a.id, "akun-1"));

        // Releasing the account drops its lock too: nothing stays held by a
        // deleted account.
        store.release_account("akun-1").unwrap();
        assert_eq!(store.get(&a.id).unwrap().lock_at, None);
        assert!(store.available_for(&a.id, "akun-2"));
    }

    #[test]
    fn held_entry_cannot_be_removed() {
        let dir = temp_dir("held");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        store.assign(&a.id, "akun-1", false).unwrap();
        assert_eq!(store.remove(&a.id).unwrap(), Err("held"));
        store.release_account("akun-1").unwrap();
        assert_eq!(store.remove(&a.id).unwrap(), Ok(()));
    }

    #[test]
    fn bulk_import_reports_each_line() {
        let dir = temp_dir("import");
        let mut store = ProxyStore::load(&dir);
        let report = store
            .import_text(
                "socks5://1.2.3.4:1080:user:pass\n\
                 5.6.7.8:8080:http:u2:p2:DE\n\
                 1.2.3.4:1080:socks5\n\
                 nonsense\n\
                 9.9.9.9:99999:http\n\n",
            )
            .unwrap();
        assert_eq!(report.added.len(), 2, "{:?}", report.rejected.iter().map(|r| &r.reason).collect::<Vec<_>>());
        assert_eq!(report.duplicates.len(), 1);
        assert_eq!(report.rejected.len(), 2);
        let de = store.list_view().into_iter().find(|v| v.host == "5.6.7.8").unwrap();
        assert_eq!(de.negara, "DE");
        assert_eq!(de.skema, Scheme::Http);
    }

    #[test]
    fn probe_failure_kills_after_three() {
        let dir = temp_dir("probe");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        store.record_failure(&a.id, "timeout");
        store.record_failure(&a.id, "timeout");
        assert_eq!(store.get(&a.id).unwrap().status, Status::Bebas);
        assert_eq!(store.get(&a.id).unwrap().gagal_berturut, 2);
        store.record_failure(&a.id, "timeout");
        assert_eq!(store.get(&a.id).unwrap().status, Status::Mati);

        store.record_alive(&a.id, "8.8.8.8", "US", 120);
        let entry = store.get(&a.id).unwrap();
        assert_eq!(entry.gagal_berturut, 0);
        assert_eq!(entry.status, Status::Dipegang);
        assert_eq!(entry.probe_terakhir.as_ref().unwrap().ip_keluar.as_deref(), Some("8.8.8.8"));
    }

    #[test]
    fn auto_tag_follows_the_country_actually_seen() {
        let dir = temp_dir("autotag");
        let mut store = ProxyStore::load(&dir);
        let a = store
            .add(ProxyInput { negara: String::new(), ..input("1.1.1.1", 1080) })
            .unwrap()
            .unwrap();
        assert!(store.get(&a.id).unwrap().negara_otomatis);
        store.record_alive(&a.id, "8.8.8.8", "NL", 50);
        let entry = store.get(&a.id).unwrap();
        assert_eq!(entry.negara, "NL");
        assert_eq!(entry.status, Status::Dipegang);
    }

    #[test]
    fn bad_tag_is_flagged_not_mistaken_for_ok() {
        let dir = temp_dir("badtag");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        store.record_alive(&a.id, "8.8.8.8", "DE", 50);
        let entry = store.get(&a.id).unwrap();
        assert_eq!(entry.negara, "US");
        assert_eq!(entry.status, Status::TagSalah);
    }

    #[test]
    fn iso_time_is_well_formed() {
        // 2026-12-18T00:00:00Z
        assert_eq!(civil_from_unix(1_797_552_000), (2026, 12, 18, 0, 0, 0));
        assert_eq!(civil_from_unix(0), (1970, 1, 1, 0, 0, 0));
    }
}
