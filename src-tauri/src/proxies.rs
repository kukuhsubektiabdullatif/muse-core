//! Proxy pool — minimal version (step 3).
//!
//! Only what is needed to give an account a working proxy is here: entries with
//! host/port/scheme/credentials, persistence in `pool.json`, and `assign` to an
//! account. Probe results, locks, holds and export/import come later, so this
//! file is intentionally smaller than the Electron `proxies.ts`.
//!
//! Password storage: `plain:<base64>` for now. The Electron version seals it
//! with DPAPI (`safeStorage`); that arrives with the credentials hardening step.

use crate::proxy::{Kind, Upstream};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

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
    /// Account this proxy is currently connected for.
    pub dipakai: Option<String>,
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
            dipakai: None,
        }
    }
}

/// Entry as seen by the renderer: no credentials.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyView {
    pub id: String,
    pub host: String,
    pub port: u16,
    pub skema: Scheme,
    pub negara: String,
    pub dipakai: Option<String>,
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

    pub fn get(&self, id: &str) -> Option<&ProxyEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn find_by_host_port(&self, host: &str, port: u16) -> Option<&ProxyEntry> {
        let host = host.trim().to_lowercase();
        self.entries.iter().find(|e| e.host == host && e.port == port)
    }

    /// Adds an entry. Returns `None` when host:port already exists.
    pub fn add(&mut self, input: ProxyInput) -> std::io::Result<Option<ProxyEntry>> {
        let host = input.host.trim().to_lowercase();
        if host.is_empty() || self.find_by_host_port(&host, input.port).is_some() {
            return Ok(None);
        }
        let entry = ProxyEntry {
            id: crate::accounts::new_id(),
            host,
            port: input.port,
            skema: input.skema,
            user: input.user,
            pass_enc: seal(&input.pass),
            negara: input.negara.trim().to_uppercase(),
            dipakai: None,
        };
        self.entries.push(entry.clone());
        self.save()?;
        Ok(Some(entry))
    }

    pub fn remove(&mut self, id: &str) -> std::io::Result<Option<ProxyEntry>> {
        let Some(index) = self.entries.iter().position(|e| e.id == id) else {
            return Ok(None);
        };
        let removed = self.entries.remove(index);
        self.save()?;
        Ok(Some(removed))
    }

    /// Marks the entry as used by an account (replacing any previous holder of
    /// that same account).
    pub fn assign(&mut self, proxy_id: &str, account_id: &str) -> std::io::Result<bool> {
        for entry in &mut self.entries {
            if entry.id == proxy_id {
                entry.dipakai = Some(account_id.to_string());
            } else if entry.dipakai.as_deref() == Some(account_id) {
                entry.dipakai = None;
            }
        }
        self.save()?;
        Ok(self.entries.iter().any(|e| e.id == proxy_id))
    }

    /// Drops an account's connection from every entry (proxy cleared/freed).
    pub fn release_account(&mut self, account_id: &str) -> std::io::Result<()> {
        let mut changed = false;
        for entry in &mut self.entries {
            if entry.dipakai.as_deref() == Some(account_id) {
                entry.dipakai = None;
                changed = true;
            }
        }
        if changed {
            self.save()?;
        }
        Ok(())
    }

    /// The upstream connection parameters for an entry, password decrypted.
    pub fn upstream(&self, id: &str) -> Option<Upstream> {
        let entry = self.get(id)?;
        Some(Upstream {
            kind: entry.skema.kind(),
            host: entry.host.clone(),
            port: entry.port,
            username: (!entry.user.is_empty()).then(|| entry.user.clone()),
            password: entry.pass_enc.as_deref().and_then(unseal),
        })
    }
}

fn view(entry: &ProxyEntry) -> ProxyView {
    ProxyView {
        id: entry.id.clone(),
        host: entry.host.clone(),
        port: entry.port,
        skema: entry.skema,
        negara: entry.negara.clone(),
        dipakai: entry.dipakai.clone(),
        ber_kredensial: !entry.user.is_empty() || entry.pass_enc.is_some(),
    }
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
        store.assign(&a.id, "akun-1").unwrap();
        store.assign(&b.id, "akun-1").unwrap();
        assert_eq!(store.get(&a.id).unwrap().dipakai, None);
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
}
