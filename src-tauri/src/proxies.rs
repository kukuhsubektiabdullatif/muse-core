//! Proxy pool — the Rust counterpart of `proxies.ts` / `poolProbe.ts`.
//!
//! What is here: entries (host/port/scheme/credentials/country), `pool.json`
//! persistence, bulk import (`host:port:skema:user:pass:negara`), assigning an
//! entry to an account (hold), locking an entry to one account, and probing an
//! entry for its exit IP/country/latency.
//!
//! Password storage: DPAPI (`CryptProtectData`, current user) as `enc:<base64>`,
//! the same format Electron's `safeStorage` writes; `plain:<base64>` is still
//! read for old entries and used as fallback when DPAPI is unavailable.
//! The password never reaches the UI: `ProxyView` only says whether credentials
//! are set.

use crate::proxy::{Kind, Upstream};
use crate::secrets::{seal, unseal};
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

    pub fn as_str(self) -> &'static str {
        match self {
            Scheme::Http => "http",
            Scheme::Https => "https",
            Scheme::Socks5 => "socks5",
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
    /// `enc:<base64>` (DPAPI) or legacy `plain:<base64>`; never sent to the renderer.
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
    /// Kelompok kuota Webshare pemilik entri ini (fork 0.5.0); None = manual.
    #[serde(default)]
    pub group_id: Option<String>,
    /// Kunci kanonik `protocol://username@host:port` (tanpa password).
    #[serde(default)]
    pub canonical_key: String,
    /// Proxy kelompok tidak lagi muncul di daftar Webshare terakhir.
    #[serde(default)]
    pub group_stale: bool,
    /// Urutan manual baris di tabel pool (fork 0.6.0); kecil = di atas.
    /// Data lama tanpa field ini dinormalisasi saat load mengikuti urutan file.
    #[serde(default)]
    pub sort_order: i64,
}

/// Kunci kanonik proxy: host:port saja tidak unik (IP sama bisa beda
/// kredensial), password tidak ikut agar kunci aman disimpan/dibandingkan.
pub fn canonical_key(skema: Scheme, user: &str, host: &str, port: u16) -> String {
    format!("{}://{}@{}:{}", skema.as_str(), user.trim(), host.trim().to_lowercase(), port)
}

impl ProxyEntry {
    pub fn canonical(&self) -> String {
        if self.canonical_key.is_empty() {
            canonical_key(self.skema, &self.user, &self.host, self.port)
        } else {
            self.canonical_key.clone()
        }
    }
}

/// Satu proxy dari daftar Webshare kelompok, siap diimpor ke pool.
/// Password hanya hidup di memori sampai ter-seal DPAPI di entri pool.
#[derive(Clone, Debug)]
pub struct GroupProxyInput {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    pub negara: String,
}

impl GroupProxyInput {
    pub fn canonical(&self) -> String {
        canonical_key(Scheme::Http, &self.user, &self.host, self.port)
    }
}

/// Hasil impor kelompok ke pool (id entri saja, tanpa kredensial).
#[derive(Clone, Debug, Default)]
pub struct GroupImportOutcome {
    pub added_ids: Vec<String>,
    pub adopted_ids: Vec<String>,
    pub entry_ids: Vec<String>,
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
            group_id: None,
            canonical_key: String::new(),
            group_stale: false,
            sort_order: 0,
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
    /// ISO country of the proxy's verified exit (last probe) or its tag; used
    /// only as the default timezone for an account without an explicit choice.
    pub negara_lokasi: String,
    /// Kelompok kuota pemilik entri (fork); None = entri manual.
    pub group_id: Option<String>,
    /// Entri kelompok tidak lagi ada di daftar Webshare terakhir.
    pub group_stale: bool,
    /// Urutan manual baris (kecil = di atas).
    pub sort_order: i64,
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

/// Fields the pool table may edit. `None` means "leave as is".
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxyPatch {
    /// New country tag; empty + `auto` hands the tag back to probing.
    pub negara: Option<String>,
    pub auto: Option<bool>,
    pub status: Option<Status>,
    /// Lock this entry to the account holding it.
    pub lock: Option<bool>,
}

/// One line of the bulk import.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub added: Vec<ProxyView>,
    pub rejected: Vec<ImportRejected>,
    pub duplicates: Vec<ImportDuplicate>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRejected {
    pub line: usize,
    pub reason: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDuplicate {
    pub line: usize,
    pub host: String,
    pub port: u16,
}

pub struct ProxyStore {
    file: PathBuf,
    entries: Vec<ProxyEntry>,
}

impl ProxyStore {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("pool.json");
        let mut entries = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<ProxyEntry>>(&text).ok())
            .unwrap_or_default();
        // Old entries stored as `plain:<base64>` are re-sealed with DPAPI now
        // (Electron's safeStorage format); only when sealing actually worked.
        let mut changed = false;
        for entry in &mut entries {
            if entry.canonical_key.is_empty() {
                entry.canonical_key =
                    canonical_key(entry.skema, &entry.user, &entry.host, entry.port);
                changed = true;
            }
            if let Some(stored) = entry.pass_enc.clone() {
                if stored.starts_with("plain:") {
                    if let Some(plain) = unseal(&stored) {
                        let resealed = seal(&plain);
                        if resealed.as_deref().is_some_and(|v| v.starts_with("enc:")) {
                            entry.pass_enc = resealed;
                            changed = true;
                        }
                    }
                }
            }
        }
        // Migrasi urutan manual: data lama (semua 0 / duplikat) diberi urutan
        // mengikuti posisi file saat ini, jadi tampilan tidak berubah.
        let mut seen = std::collections::HashSet::new();
        let unique = entries.iter().all(|e| seen.insert(e.sort_order));
        if !unique {
            for (i, entry) in entries.iter_mut().enumerate() {
                entry.sort_order = (i as i64) * 10;
            }
            changed = true;
        }
        let store = Self { file, entries };
        if changed {
            let _ = store.save();
        }
        store
    }

    /// Removes account references that point at accounts that are gone (or
    /// still unconfirmed hidden leftovers): such a hold would block the proxy
    /// from ever being offered in the Change IP / add-account popup. Saves when
    /// something changed.
    pub fn retain_accounts(&mut self, valid_ids: &[String]) -> std::io::Result<()> {
        let mut changed = false;
        for entry in &mut self.entries {
            let stale_holder = |id: &str| !valid_ids.iter().any(|v| v == id);
            let before = (entry.dipakai.clone(), entry.dipakai_oleh.clone(), entry.lock_at.clone());
            if entry.dipakai.as_deref().is_some_and(stale_holder) {
                entry.dipakai = None;
            }
            entry.dipakai_oleh.retain(|a| !stale_holder(a));
            if entry.lock_at.as_deref().is_some_and(stale_holder) {
                entry.lock_at = None;
                entry.lock_waktu = None;
            }
            if before != (entry.dipakai.clone(), entry.dipakai_oleh.clone(), entry.lock_at.clone()) {
                // A held entry becomes free again.
                if entry.status == Status::Dipegang && entry.dipakai.is_none() && entry.dipakai_oleh.is_empty() {
                    entry.status = Status::Bebas;
                }
                changed = true;
            }
        }
        if changed {
            self.save()?;
        }
        Ok(())
    }
    fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        // Atomic write (same reason as accounts.json): never a torn pool file.
        let tmp = self.file.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(&self.entries)?)?;
        fs::rename(&tmp, &self.file)
    }

    pub fn list_view(&self) -> Vec<ProxyView> {
        let mut sorted: Vec<&ProxyEntry> = self.entries.iter().collect();
        sorted.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.host.cmp(&b.host))
                .then_with(|| a.port.cmp(&b.port))
        });
        sorted.into_iter().map(view).collect()
    }

    /// Pindahkan satu entri naik (-1) / turun (+1) dalam urutan manual.
    /// Urutan dinormalisasi ulang (0,10,20,...) lalu disimpan; tepi = no-op.
    pub fn reorder(&mut self, id: &str, direction: i64) -> std::io::Result<Vec<ProxyView>> {
        let mut order: Vec<String> = self.list_view().into_iter().map(|v| v.id).collect();
        if let Some(pos) = order.iter().position(|x| x == id) {
            let target = pos as i64 + direction.signum();
            if direction != 0 && target >= 0 && (target as usize) < order.len() {
                order.swap(pos, target as usize);
                for (i, entry_id) in order.iter().enumerate() {
                    if let Some(entry) = self.entries.iter_mut().find(|e| &e.id == entry_id) {
                        entry.sort_order = (i as i64) * 10;
                    }
                }
                self.save()?;
            }
        }
        Ok(self.list_view())
    }

    /// Raw stored entries (backup export; secrets stay sealed here).
    pub fn all_entries(&self) -> &[ProxyEntry] {
        &self.entries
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
        let canonical_key = canonical_key(skema, &user, &host, port);
        // Entri baru selalu di urutan paling bawah (impor/adopsi kelompok juga).
        let sort_order = self.entries.iter().map(|e| e.sort_order).max().map_or(0, |m| m + 10);
        ProxyEntry {
            sort_order,
            id: crate::accounts::new_id(),
            host,
            port,
            skema,
            user,
            canonical_key,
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
                Err(reason) => report.rejected.push(ImportRejected { line, reason }),
                Ok(input) => {
                    let host = input.host.clone();
                    let port = input.port;
                    match self.add(input)? {
                        Some(entry) => report.added.push(view(&entry)),
                        None => report.duplicates.push(ImportDuplicate { line, host, port }),
                    }
                }
            }
        }
        Ok(report)
    }

    /// Applies an edit from the pool table (Electron `updateAsync`).
    pub fn update(&mut self, id: &str, patch: ProxyPatch) -> std::io::Result<Vec<ProxyView>> {
        if let Some(index) = self.entries.iter().position(|e| e.id == id) {
            let auto = patch.auto == Some(true);
            if let Some(tag) = patch.negara.as_deref() {
                let auto = patch.auto.unwrap_or(false);
                apply_tag_change(&mut self.entries[index], tag, auto);
            } else if auto {
                // Back to auto: adopt the country the last probe saw, if any.
                self.entries[index].negara_otomatis = true;
                adopt_detected_country(&mut self.entries[index], None);
            }
            if let Some(status) = patch.status {
                self.entries[index].status = status;
            }
            if let Some(lock) = patch.lock {
                let entry = &mut self.entries[index];
                // Lock belongs to the account holding the proxy; locking without
                // a holder is refused (a lock must never be orphaned).
                let holder = entry.lock_at.clone().or_else(|| entry.dipakai.clone());
                if lock {
                    if let Some(holder) = holder {
                        entry.lock_at = Some(holder);
                        if entry.lock_waktu.is_none() {
                            entry.lock_waktu = Some(now_iso());
                        }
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
        if entry.status != Status::Mati && entry.status != Status::TagSalah {
            entry.status = Status::Dipegang;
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

    #[cfg(test)]
    fn get_mut_for_test(&mut self, id: &str) -> &mut ProxyEntry {
        self.entries.iter_mut().find(|e| e.id == id).unwrap()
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


    /// Snapshot entri untuk rollback transaksi kelompok.
    pub fn snapshot_entries(&self) -> Vec<ProxyEntry> {
        self.entries.clone()
    }

    /// Pulihkan snapshot (rollback); simpan ulang ke disk.
    pub fn restore_entries(&mut self, entries: Vec<ProxyEntry>) -> std::io::Result<()> {
        self.entries = entries;
        self.save()
    }

    /// Cek konflik impor kelompok tanpa mengubah apa pun: proxy yang sudah
    /// milik kelompok lain tidak boleh dipindah/dihitung dobel diam-diam.
    pub fn check_group_conflicts(
        &self,
        group_id: &str,
        incoming: &[GroupProxyInput],
    ) -> Result<(), String> {
        for input in incoming {
            let canonical = input.canonical();
            if let Some(entry) = self.entries.iter().find(|e| e.canonical() == canonical) {
                if let Some(owner) = entry.group_id.as_deref() {
                    if owner != group_id {
                        return Err(format!(
                            "proxy {}:{} sudah masuk kelompok lain; kemungkinan API key ini dari akun Webshare yang sama, impor dibatalkan agar kuota tidak dihitung dobel",
                            entry.host, entry.port
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Impor proxy kelompok ke pool secara atomik: entri manual yang sama
    /// (canonical cocok) diadopsi (group_id diisi, kunci akun dipertahankan),
    /// yang belum ada dibuat baru. Gagal simpan = rollback memori.
    pub fn apply_group_import(
        &mut self,
        group_id: &str,
        incoming: &[GroupProxyInput],
    ) -> Result<GroupImportOutcome, String> {
        self.check_group_conflicts(group_id, incoming)?;
        let backup = self.entries.clone();
        let mut outcome = GroupImportOutcome::default();
        let mut seen: Vec<String> = Vec::new();
        for input in incoming {
            let canonical = input.canonical();
            if seen.contains(&canonical) {
                continue;
            }
            seen.push(canonical.clone());
            if let Some(entry) = self.entries.iter_mut().find(|e| e.canonical() == canonical) {
                let adopted = entry.group_id.is_none();
                entry.group_id = Some(group_id.to_string());
                entry.canonical_key = canonical;
                entry.group_stale = false;
                // Kredensial segar dari Webshare; kunci/hold akun tidak disentuh.
                entry.user = input.user.clone();
                entry.pass_enc = seal(&input.pass);
                if !input.negara.trim().is_empty() {
                    entry.negara = input.negara.trim().to_uppercase();
                }
                if adopted {
                    outcome.adopted_ids.push(entry.id.clone());
                }
                outcome.entry_ids.push(entry.id.clone());
            } else {
                let mut entry = self.new_entry(
                    input.host.trim().to_lowercase(),
                    input.port,
                    Scheme::Http,
                    input.user.clone(),
                    &input.pass,
                    &input.negara,
                );
                entry.group_id = Some(group_id.to_string());
                outcome.added_ids.push(entry.id.clone());
                outcome.entry_ids.push(entry.id.clone());
                self.entries.push(entry);
            }
        }
        // Entri kelompok yang tidak lagi di daftar Webshare = stale, tidak dihapus.
        for entry in &mut self.entries {
            if entry.group_id.as_deref() == Some(group_id) && !seen.contains(&entry.canonical()) {
                entry.group_stale = true;
            }
        }
        if let Err(e) = self.save() {
            self.entries = backup;
            return Err(format!("gagal menyimpan pool proxy: {e}"));
        }
        Ok(outcome)
    }

    /// Lepas kepemilikan kelompok (kelompok dihapus): proxy tetap di pool
    /// sebagai entri manual, kunci akun tidak berubah.
    pub fn clear_group(&mut self, group_id: &str) -> std::io::Result<()> {
        for entry in &mut self.entries {
            if entry.group_id.as_deref() == Some(group_id) {
                entry.group_id = None;
                entry.group_stale = false;
            }
        }
        self.save()
    }

    /// Entri milik satu kelompok (untuk kunci akun sekali klik).
    pub fn group_entries(&self, group_id: &str) -> Vec<ProxyEntry> {
        self.entries
            .iter()
            .filter(|e| e.group_id.as_deref() == Some(group_id))
            .cloned()
            .collect()
    }

    /// Lepas hold/kunci akun lain dari satu entri (pilihan eksplisit timpa).
    pub fn release_entry_others(
        &mut self,
        proxy_id: &str,
        keep_account: &str,
    ) -> std::io::Result<Vec<String>> {
        let mut released = Vec::new();
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == proxy_id) {
            for account in entry.dipakai_oleh.clone() {
                if account != keep_account {
                    released.push(account);
                }
            }
            if let Some(holder) = entry.dipakai.clone() {
                if holder != keep_account && !released.contains(&holder) {
                    released.push(holder);
                }
            }
            if let Some(locked) = entry.lock_at.clone() {
                if locked != keep_account && !released.contains(&locked) {
                    released.push(locked);
                }
            }
            entry.dipakai_oleh.retain(|a| a == keep_account);
            if entry.dipakai.as_deref() != Some(keep_account) {
                entry.dipakai = None;
            }
            if entry.lock_at.as_deref() != Some(keep_account) {
                entry.lock_at = None;
                entry.lock_waktu = None;
            }
        }
        self.save()?;
        Ok(released)
    }

    /// Kembalikan akun lain ke daftar pemakai entri (pilihan pakai bersama
    /// sesudah ganti proxy terverifikasi).
    pub fn restore_entry_sharers(
        &mut self,
        proxy_id: &str,
        sharers: &[String],
    ) -> std::io::Result<()> {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == proxy_id) {
            for account in sharers {
                if !entry.dipakai_oleh.contains(account) {
                    entry.dipakai_oleh.push(account.clone());
                }
            }
        }
        self.save()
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

    /// Records a successful probe (or a successful exit read while in use):
    /// Electron `recordAlive` -> `markProbed` with the verified country.
    #[allow(dead_code)]
    pub fn record_alive(&mut self, id: &str, ip: &str, country: &str, latency_ms: u64) {
        let country = country.trim().to_uppercase();
        let verified = is_country(&country);
        let info = ExitInfo {
            ip: ip.to_string(),
            country: verified.then_some(country),
        };
        self.record_alive_outcome(id, info, latency_ms);
    }
    /// Electron `recordReachable`: the proxy answered through the fallback
    /// check but the country could not be verified. Streak resets; the status
    /// follows the tag (a bad tag stays bad, everything else is reachable).
    #[allow(dead_code)]
    pub fn record_reachable(&mut self, id: &str, country: Option<&str>) -> Option<ProxyView> {
        let result = {
            let entry = self.entries.iter_mut().find(|e| e.id == id)?;
            entry.gagal_berturut = 0;
            entry.negara_belum_terverifikasi = true;
            adopt_detected_country(entry, country);
            if entry.status != Status::Dipegang {
                entry.status = classify_reachable(entry.status);
            }
            view(entry)
        };
        let _ = self.save();
        Some(result)
    }

    /// Electron `markProbed`: the one place that applies probe outcomes.
    pub fn mark_probed(&mut self, id: &str, probe: Probe, outcome: ProbeOutcome) -> Option<ProxyView> {
        let result = {
            let entry = self.entries.iter_mut().find(|e| e.id == id)?;
            let previous = entry.status;
            let verdict = classify_probe(entry, &outcome);
            if outcome.ok && !outcome.unverified {
                adopt_detected_country(entry, outcome.country.as_deref());
            }
            if verdict.good {
                entry.probe_terakhir = Some(probe);
                entry.gagal_berturut = 0;
                entry.negara_belum_terverifikasi = outcome.unverified;
                entry.status = verdict.status;
            } else if verdict.tag_salah {
                // The proxy answered, so the last probe is meaningful: show it.
                entry.probe_terakhir = Some(probe);
                entry.gagal_berturut = 0;
                entry.negara_belum_terverifikasi = outcome.unverified;
                entry.status = if previous == Status::Dipegang { Status::Dipegang } else { verdict.status };
            } else {
                // Not a single packet got through: keep the last successful probe.
                entry.gagal_berturut += 1;
                entry.gagal_terakhir = Some(probe.waktu);
                if let Some(err) = outcome.error.as_deref() {
                    entry.gagal_cause = Some(err.chars().take(160).collect());
                }
                if entry.gagal_berturut >= 3 {
                    // Three failures in a row take the entry out of service. An
                    // account still holding it keeps the hold.
                    entry.status = if previous == Status::Dipegang { Status::Dipegang } else { Status::Mati };
                } else if previous == Status::Dipegang {
                    entry.status = Status::Dipegang;
                } else if entry.status == Status::TagSalah && !entry.negara_otomatis {
                    entry.status = Status::TagSalah;
                } else {
                    entry.status = Status::Bebas;
                }
            }
            view(entry)
        };
        let _ = self.save();
        Some(result)
    }

    /// Records a failed probe (`markProbed` with a network error).
    #[allow(dead_code)]
    pub fn record_failure(&mut self, id: &str, cause: &str) {
        let probe = Probe {
            ip_keluar: None,
            negara_keluar: None,
            latency_ms: None,
            waktu: now_iso(),
        };
        let outcome = ProbeOutcome {
            ok: false,
            ip: None,
            country: None,
            latency_ms: 0,
            unverified: false,
            error: Some(cause.to_string()),
        };
        self.mark_probed(id, probe, outcome);
    }

    /// Electron `recordProbe`: one probe outcome -> `markProbed`, returning the
    /// entry as the renderer sees it.
    pub fn record_probe(&mut self, id: &str, outcome: &ProbeOutcome) -> Option<ProxyView> {
        let probe = probe_from_outcome(outcome);
        let outcome = normalize_outcome(outcome);
        self.mark_probed(id, probe, outcome)
    }

    /// Electron `recordAlive`: a probe that answered through the alive check.
    pub fn record_alive_outcome(&mut self, id: &str, info: ExitInfo, latency_ms: u64) -> Option<ProxyView> {
        let country = info.country.clone().unwrap_or_default();
        let verified = is_country(&country);
        let probe = Probe {
            ip_keluar: (!info.ip.trim().is_empty()).then(|| info.ip.trim().to_string()),
            negara_keluar: verified.then(|| country.clone()),
            latency_ms: Some(latency_ms),
            waktu: now_iso(),
        };
        let outcome = ProbeOutcome {
            ok: true,
            ip: Some(info.ip),
            country: verified.then_some(country),
            latency_ms,
            unverified: !verified,
            error: None,
        };
        self.mark_probed(id, probe, outcome)
    }
    /// JSON export: every entry as plain values, password included so the file
    /// can be imported on another machine. Account bindings are dropped.
    pub fn export_json(&self) -> ExportFile {
        let proxies = self
            .entries
            .iter()
            .map(|e| ExportItem {
                host: e.host.clone(),
                port: e.port,
                skema: e.skema,
                user: e.user.clone(),
                pass: e.pass_enc.as_deref().and_then(unseal).unwrap_or_default(),
                negara: e.negara.clone(),
                negara_otomatis: e.negara_otomatis,
                probe_terakhir: e.probe_terakhir.as_ref().map(|p| ExportProbe {
                    ip_keluar: p.ip_keluar.clone(),
                    negara_keluar: p.negara_keluar.clone(),
                    latency_ms: p.latency_ms,
                    waktu: p.waktu.clone(),
                }),
            })
            .collect();
        ExportFile {
            app: "museroom".into(),
            kind: "proxy-pool".into(),
            versi: 1,
            dibuat: now_iso(),
            proxies,
        }
    }

    /// JSON import: merge into the pool, never overwrite it. Entries arrive
    /// free and unprobed; validation is the same as the bulk text import.
    pub fn import_json(&mut self, data: &serde_json::Value) -> std::io::Result<ImportReport> {
        let mut report = ImportReport { added: Vec::new(), duplicates: Vec::new(), rejected: Vec::new() };
        let list = if let Some(arr) = data.as_array() {
            Some(arr.clone())
        } else if let Some(arr) = data.get("proxies").and_then(|v| v.as_array()) {
            Some(arr.clone())
        } else {
            None
        };
        let Some(list) = list else {
            report.rejected.push(ImportRejected { line: 0, reason: "not a proxy pool file".into() });
            return Ok(report);
        };
        let mut seen_in_batch: Vec<String> = Vec::new();
        for (i, raw) in list.iter().enumerate() {
            let line = i + 1;
            let Some(obj) = raw.as_object() else {
                report.rejected.push(ImportRejected { line, reason: "not an object".into() });
                continue;
            };
            let host = js_str(obj.get("host")).trim().to_string();
            let skema = match obj.get("skema") {
                Some(serde_json::Value::Null) | None => "http".to_string(),
                Some(v) => js_str(Some(v)),
            };
            let negara = js_str(obj.get("negara")).trim().to_uppercase();
            let user = js_str(obj.get("user"));
            let pass = match obj.get("pass") {
                Some(serde_json::Value::Null) | None => js_str(obj.get("password")),
                Some(v) => js_str(Some(v)),
            };
            if host.is_empty() {
                report.rejected.push(ImportRejected { line, reason: "host is empty".into() });
                continue;
            }
            if !valid_host(&host) {
                report.rejected.push(ImportRejected { line, reason: "invalid host".into() });
                continue;
            }
            let port = match js_number(obj.get("port")) {
                Some(p) if p >= 1.0 && p <= 65535.0 && p.fract() == 0.0 => p as u16,
                _ => {
                    report.rejected.push(ImportRejected { line, reason: "port must be 1-65535".into() });
                    continue;
                }
            };
            let Some(skema) = Scheme::parse(&skema) else {
                report.rejected.push(ImportRejected {
                    line,
                    reason: "scheme must be http, https or socks5".into(),
                });
                continue;
            };
            if !negara.is_empty() && !is_country(&negara) {
                report.rejected.push(ImportRejected { line, reason: "country must be 2 letters".into() });
                continue;
            }
            if user.is_empty() && !pass.is_empty() {
                report.rejected.push(ImportRejected { line, reason: "password without user".into() });
                continue;
            }
            if user.len() > 128 || pass.len() > 256 {
                report.rejected.push(ImportRejected { line, reason: "user or password is too long".into() });
                continue;
            }
            let key = format!("{}:{}", host.to_lowercase(), port);
            if seen_in_batch.iter().any(|k| *k == key) || self.find_by_host_port(&host, port).is_some() {
                report.duplicates.push(ImportDuplicate { line, host: host.to_lowercase(), port });
                continue;
            }
            seen_in_batch.push(key);
            let input = ProxyInput { host, port, skema, user, pass, negara };
            if let Some(entry) = self.add(input)? {
                report.added.push(view(&entry));
            }
        }
        Ok(report)
    }
}

/// Outcome of one probe, same fields as Electron's `PoolProbeOutcome`.
#[derive(Clone, Debug)]
pub struct ProbeOutcome {
    pub ok: bool,
    pub ip: Option<String>,
    pub country: Option<String>,
    pub latency_ms: u64,
    /// The proxy answered, but its exit country could not be verified.
    pub unverified: bool,
    pub error: Option<String>,
}

/// `classifyProbe` result.
struct Verdict {
    good: bool,
    tag_salah: bool,
    status: Status,
}

fn probe_from_outcome(outcome: &ProbeOutcome) -> Probe {
    let country = outcome.country.as_deref().unwrap_or("").trim().to_uppercase();
    let verified = outcome.ok && !outcome.unverified && is_country(&country);
    Probe {
        ip_keluar: if outcome.ok {
            outcome
                .ip
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        } else {
            None
        },
        negara_keluar: verified.then(|| country.clone()),
        latency_ms: if outcome.ok { Some(outcome.latency_ms) } else { None },
        waktu: now_iso(),
    }
}

fn normalize_outcome(outcome: &ProbeOutcome) -> ProbeOutcome {
    let country = outcome.country.as_deref().unwrap_or("").trim().to_uppercase();
    let verified = outcome.ok && !outcome.unverified && is_country(&country);
    ProbeOutcome {
        ok: outcome.ok,
        ip: outcome.ip.clone(),
        country: verified.then_some(country),
        latency_ms: outcome.latency_ms,
        unverified: outcome.ok && outcome.unverified,
        error: outcome.error.clone(),
    }
}
fn classify_reachable(status: Status) -> Status {
    if status == Status::TagSalah {
        Status::TagSalah
    } else {
        Status::Bebas
    }
}

fn classify_probe(entry: &ProxyEntry, outcome: &ProbeOutcome) -> Verdict {
    let tag = entry.negara.trim().to_uppercase();
    let seen = outcome.country.as_deref().unwrap_or("").trim().to_uppercase();
    if !outcome.ok {
        let dead = entry.gagal_berturut + 1 >= 3;
        let keep = entry.status == Status::Dipegang || entry.status == Status::TagSalah;
        return Verdict {
            good: false,
            tag_salah: false,
            status: if dead {
                Status::Mati
            } else if keep {
                entry.status
            } else {
                Status::Bebas
            },
        };
    }
    if outcome.unverified {
        // The proxy answered but the exit country is unknown: trust the tag.
        return Verdict { good: true, tag_salah: false, status: Status::Bebas };
    }
    if !tag.is_empty() && seen != tag {
        // An auto tag is not a promise: it takes the detected country instead.
        if entry.negara_otomatis {
            return Verdict { good: true, tag_salah: false, status: Status::Bebas };
        }
        // A proxy that was just proven alive keeps its hold/verdict on one mismatch.
        return Verdict { good: false, tag_salah: true, status: classify_reachable(entry.status) };
    }
    Verdict { good: true, tag_salah: false, status: Status::Bebas }
}

fn is_country(value: &str) -> bool {
    value.len() == 2 && value.chars().all(|c| c.is_ascii_uppercase())
}

/// Auto tags follow the country the last probe saw through the proxy.
fn adopt_detected_country(entry: &mut ProxyEntry, seen_country: Option<&str>) {
    if !entry.negara_otomatis {
        return;
    }
    let raw = seen_country
        .map(|s| s.to_string())
        .or_else(|| entry.probe_terakhir.as_ref().and_then(|p| p.negara_keluar.clone()))
        .unwrap_or_default();
    let seen = raw.trim().to_uppercase();
    if is_country(&seen) {
        entry.negara = seen;
    }
}

/// Electron `applyTagChange`: a pinned tag has not been verified yet; a hold or
/// `mati` is left untouched; the last seen country confirms or warns.
fn apply_tag_change(entry: &mut ProxyEntry, raw: &str, auto: bool) {
    let next = raw.trim().to_uppercase();
    entry.negara_otomatis = auto;
    if !auto && entry.negara == next {
        return;
    }
    entry.negara = next.clone();
    if auto {
        adopt_detected_country(entry, None);
        return;
    }
    if entry.status == Status::Dipegang || entry.status == Status::Mati {
        return;
    }
    let seen = entry
        .probe_terakhir
        .as_ref()
        .and_then(|p| p.negara_keluar.clone())
        .unwrap_or_default()
        .trim()
        .to_uppercase();
    // A tag you just pinned is yours: a mismatch shown now is only a warning.
    entry.status = Status::Bebas;
    entry.negara_belum_terverifikasi = !(!next.is_empty() && seen == next);
}

/// JS `String(v ?? '')` for the JSON export/import fields.
fn js_str(v: Option<&serde_json::Value>) -> String {
    match v {
        None | Some(serde_json::Value::Null) => String::new(),
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// JS `Number(v)` for a port-like JSON value.
fn js_number(v: Option<&serde_json::Value>) -> Option<f64> {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_f64(),
        Some(serde_json::Value::String(s)) => s.trim().parse::<f64>().ok(),
        Some(serde_json::Value::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
        _ => Some(0.0),
    }
}

fn valid_host(host: &str) -> bool {
    let plain = !host.is_empty()
        && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    let bracketed = host.starts_with('[')
        && host.ends_with(']')
        && host.len() > 2
        && host[1..host.len() - 1].chars().all(|c| c.is_ascii_hexdigit() || c == ':');
    plain || bracketed
}

/// One entry inside an exported JSON file (password in plain text).
#[derive(Debug, Serialize, Deserialize)]
pub struct ExportFile {
    pub app: String,
    pub kind: String,
    pub versi: u32,
    pub dibuat: String,
    pub proxies: Vec<ExportItem>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportItem {
    pub host: String,
    pub port: u16,
    pub skema: Scheme,
    pub user: String,
    pub pass: String,
    pub negara: String,
    pub negara_otomatis: bool,
    pub probe_terakhir: Option<ExportProbe>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportProbe {
    pub ip_keluar: Option<String>,
    pub negara_keluar: Option<String>,
    pub latency_ms: Option<u64>,
    pub waktu: String,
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
        negara_lokasi: entry
            .probe_terakhir
            .as_ref()
            .and_then(|p| p.negara_keluar.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| entry.negara.clone()),
        group_id: entry.group_id.clone(),
        group_stale: entry.group_stale,
        sort_order: entry.sort_order,
    }
}

// ---------------------------------------------------------------------------
// Bulk import line
// ---------------------------------------------------------------------------

/// Parses one import line, following Electron's `parseLine`:
///
/// URL-style: `scheme://host:port:user:pass[:negara]` (the provider link has
/// no credentials: user+pass required).
/// Plain: `host:port:scheme[:user[:pass]][:negara]`.
///
/// The country tag is always the last field when it looks like one (2
/// letters); everything after the user is the password, so passwords may
/// contain ':'.
fn parse_line(raw: &str) -> Result<ProxyInput, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err("baris kosong".into());
    }

    let lower = text.to_ascii_lowercase();
    let (scheme, body) = if let Some(rest) = lower.strip_prefix("socks5://").map(|_| &text["socks5://".len()..]) {
        (Some(Scheme::Socks5), rest)
    } else if let Some(rest) = lower.strip_prefix("http://").map(|_| &text["http://".len()..]) {
        (Some(Scheme::Http), rest)
    } else if let Some(rest) = lower.strip_prefix("https://").map(|_| &text["https://".len()..]) {
        (Some(Scheme::Https), rest)
    } else {
        (None, text)
    };

    let fields: Vec<&str> = body.split(':').map(str::trim).collect();
    if scheme.is_some() && fields.len() < 2 {
        return Err("format: skema://host:port:user:pass[:negara]".into());
    }
    if scheme.is_none() && fields.len() < 3 {
        return Err("format: host:port:skema[:user[:pass]][:negara]".into());
    }

    let host = fields[0].to_ascii_lowercase();
    if host.is_empty() {
        return Err("host kosong".into());
    }
    if !valid_host(&host) {
        return Err("host tidak valid".into());
    }
    if !fields[1].chars().all(|c| c.is_ascii_digit()) || fields[1].is_empty() {
        return Err("port bukan angka".into());
    }
    let port: u16 = match fields[1].parse() {
        Ok(0) | Err(_) => return Err("port harus 1-65535".into()),
        Ok(p) => p,
    };
    let skema = match scheme {
        Some(s) => s,
        None => Scheme::parse(fields[2]).ok_or_else(|| "skema harus http, https, atau socks5".to_string())?,
    };
    let mut rest: Vec<&str> = if scheme.is_some() { fields[2..].to_vec() } else { fields[3..].to_vec() };
    if scheme.is_some() && rest.len() < 2 {
        return Err("format: skema://host:port:user:pass (tautan provider tanpa kredensial)".into());
    }

    // The country tag is always the last field, provided it looks like a tag.
    let mut negara = String::new();
    if let Some(last) = rest.last() {
        if last.len() == 2 && last.chars().all(|c| c.is_ascii_alphabetic()) {
            negara = last.to_ascii_uppercase();
            rest.pop();
        }
    }

    // What is left is [user] or [user, ...password parts].
    let user = rest.first().map(|s| s.to_string()).unwrap_or_default();
    let pass = if rest.len() > 1 { rest[1..].join(":") } else { String::new() };

    if user.is_empty() && !pass.is_empty() {
        return Err("password tanpa user".into());
    }
    if user.len() > 128 {
        return Err("user terlalu panjang".into());
    }
    if pass.len() > 256 {
        return Err("password terlalu panjang".into());
    }
    if pass.contains('/') {
        return Err("password tidak boleh mengandung \"/\"".into());
    }
    if user.contains('/') {
        return Err("user tidak boleh mengandung \"/\"".into());
    }
    Ok(ProxyInput { host, port, skema, user, pass, negara })
}

// ---------------------------------------------------------------------------
// Probe
// ---------------------------------------------------------------------------

/// Exit IP + country seen through a proxy.
#[derive(Clone, Debug)]
pub struct ExitInfo {
    pub ip: String,
    pub country: Option<String>,
}

/// Richer exit read for the pre-entry route checker (IP + country + city).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitDetails {
    pub ip: String,
    pub country: Option<String>,
    pub city: Option<String>,
}

/// Exit IP, country and city through `upstream` (or direct when `None`).
/// Same lookup order as `exit_info_through`; prefers an answer with a country.
pub async fn exit_details_through(upstream: Option<&Upstream>) -> Option<ExitDetails> {
    let attempts: [(&str, &str); 3] = [("ipinfo.io", "/json"), ("ipwho.is", "/"), ("ipapi.is", "/")];
    let mut seen: Option<ExitDetails> = None;
    for (host, path) in attempts {
        let raw = lookup_via(upstream, host, path).await;
        let Some(json) = raw else { continue };
        let Some(info) = parse_details(host, &json) else { continue };
        if info.country.is_some() {
            return Some(info);
        }
        seen = Some(info);
    }
    seen
}

fn parse_details(host: &str, json: &serde_json::Value) -> Option<ExitDetails> {
    let ip = json.get("ip").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if ip.is_empty() {
        return None;
    }
    if host == "ipwho.is" && json.get("success").and_then(|v| v.as_bool()) == Some(false) {
        return None;
    }
    let raw_country = match host {
        "ipinfo.io" => json.get("country").and_then(|v| v.as_str()).unwrap_or(""),
        "ipwho.is" => json.get("country_code").and_then(|v| v.as_str()).unwrap_or(""),
        _ => json
            .get("location")
            .and_then(|l| l.get("country_code"))
            .and_then(|v| v.as_str())
            .unwrap_or(""),
    };
    let city = match host {
        "ipinfo.io" => json.get("city").and_then(|v| v.as_str()).unwrap_or(""),
        "ipwho.is" => json.get("city").and_then(|v| v.as_str()).unwrap_or(""),
        _ => json.get("location").and_then(|l| l.get("city")).and_then(|v| v.as_str()).unwrap_or(""),
    };
    let country = raw_country.trim().to_uppercase();
    let city = city.trim();
    Some(ExitDetails {
        ip,
        country: is_country(&country).then_some(country),
        city: (!city.is_empty()).then(|| city.to_string()),
    })
}

/// Probes an entry through itself: exit IP + country via the lookup services.
/// The alive-check fallback on failure is run by the caller (`PoolProber.runEntry`).
pub async fn probe(upstream: &Upstream) -> ProbeOutcome {
    let started = Instant::now();
    let info = exit_info_through(upstream, false).await;
    let latency_ms = started.elapsed().as_millis() as u64;
    match info {
        Some(info) => ProbeOutcome {
            ok: true,
            ip: Some(info.ip),
            country: info.country.clone(),
            latency_ms,
            unverified: info.country.is_none(),
            error: None,
        },
        None => ProbeOutcome {
            ok: false,
            ip: None,
            country: None,
            latency_ms,
            unverified: false,
            error: Some("proxy tidak menjawab".into()),
        },
    }
}
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(15);

/// Exit IP + country through the proxy. Order same as Electron
/// (`exitInfoThrough`): ipinfo.io, ipwho.is, ipapi.is. `quick` stops after
/// the first service that answers with an IP (alive check).
///
/// Go over plain HTTP on purpose: many free proxies only tunnel port 80, and
/// ipinfo.io still answers JSON on port 80. (No TLS stack in the Rust core.)
pub async fn exit_info_through(upstream: &Upstream, quick: bool) -> Option<ExitInfo> {
    let attempts: [(&str, &str); 3] = [("ipinfo.io", "/json"), ("ipwho.is", "/"), ("ipapi.is", "/")];
    let mut seen: Option<ExitInfo> = None;
    for (host, path) in attempts {
        let raw = lookup(upstream, host, path).await;
        let Some(json) = raw else { continue };
        let Some(info) = parse_lookup(host, &json) else { continue };
        if info.country.is_some() {
            return Some(info);
        }
        seen = Some(info);
        if quick {
            break;
        }
    }
    seen
}

async fn lookup(upstream: &Upstream, host: &str, path: &str) -> Option<serde_json::Value> {
    lookup_via(Some(upstream), host, path).await
}

async fn lookup_via(upstream: Option<&Upstream>, host: &str, path: &str) -> Option<serde_json::Value> {
    let body = match tokio::time::timeout(LOOKUP_TIMEOUT, read_lookup(upstream, host, path)).await {
        Ok(Ok(body)) => body,
        _ => return None,
    };
    serde_json::from_str(body.trim()).ok()
}

async fn read_lookup(upstream: Option<&Upstream>, host: &str, path: &str) -> Result<String, String> {
    use tokio::io::AsyncReadExt;
    let mut stream = match upstream {
        Some(up) => up.connect(host, 80).await.map_err(|e| format!("proxy tidak menjawab: {e}"))?,
        None => tokio::net::TcpStream::connect((host, 80))
            .await
            .map_err(|e| format!("koneksi langsung gagal: {e}"))?,
    };
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nAccept: application/json\r\nUser-Agent: museroom-probe\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).await.map_err(|e| format!("proxy menutup koneksi: {e}"))?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.map_err(|e| format!("jawaban tidak terbaca: {e}"))?;
    http_body(&String::from_utf8_lossy(&raw))
}

fn http_body(text: &str) -> Result<String, String> {
    let head_end = text.find("\r\n\r\n").ok_or("jawaban bukan HTTP")?;
    let head = &text[..head_end];
    let status = head.lines().next().unwrap_or("");
    if !status.contains(" 200") {
        return Err(format!("layanan membalas: {status}"));
    }
    let body = &text[head_end + 4..];
    if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        let mut joined = String::new();
        let mut body = body;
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
        return Ok(joined);
    }
    Ok(body.to_string())
}
/// Parses one lookup answer into IP + country (2-letter country or None).
fn parse_lookup(host: &str, json: &serde_json::Value) -> Option<ExitInfo> {
    let ip = json.get("ip").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if ip.is_empty() {
        return None;
    }
    if host == "ipwho.is" && json.get("success").and_then(|v| v.as_bool()) == Some(false) {
        return None;
    }
    let raw_country = match host {
        "ipinfo.io" => json.get("country").and_then(|v| v.as_str()).unwrap_or(""),
        "ipwho.is" => json.get("country_code").and_then(|v| v.as_str()).unwrap_or(""),
        _ => json
            .get("location")
            .and_then(|l| l.get("country_code"))
            .and_then(|v| v.as_str())
            .unwrap_or(""),
    };
    let country = raw_country.trim().to_uppercase();
    Some(ExitInfo {
        ip,
        country: is_country(&country).then_some(country),
    })
}
pub fn now_iso() -> String {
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



#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("museroom-pool-{name}"));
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


    fn group_input(host: &str, port: u16, user: &str) -> GroupProxyInput {
        GroupProxyInput {
            host: host.into(),
            port,
            user: user.into(),
            pass: "pass-kelompok".into(),
            negara: "US".into(),
        }
    }

    #[test]
    fn canonical_key_tanpa_password_dan_beda_user_beda_kunci() {
        assert_eq!(
            canonical_key(Scheme::Http, "user1", "1.2.3.4", 8168),
            "http://user1@1.2.3.4:8168"
        );
        assert_ne!(
            canonical_key(Scheme::Http, "user1", "1.2.3.4", 8168),
            canonical_key(Scheme::Http, "user2", "1.2.3.4", 8168)
        );
    }

    #[test]
    fn impor_kelompok_mengadopsi_manual_dan_kunci_akun_utuh() {
        let dir = temp_dir("group-adopt");
        let mut store = ProxyStore::load(&dir);
        let manual = store
            .add(ProxyInput {
                host: "1.2.3.4".into(),
                port: 8168,
                skema: Scheme::Http,
                user: "user1".into(),
                pass: "lama".into(),
                negara: String::new(),
            })
            .unwrap()
            .unwrap();
        store.assign(&manual.id, "akun-a", true).unwrap();
        let outcome = store
            .apply_group_import(
                "grp-a",
                &[group_input("1.2.3.4", 8168, "user1"), group_input("5.6.7.8", 9000, "user1")],
            )
            .unwrap();
        assert_eq!(outcome.adopted_ids, vec![manual.id.clone()]);
        assert_eq!(outcome.added_ids.len(), 1);
        let adopted = store.get(&manual.id).unwrap();
        assert_eq!(adopted.group_id.as_deref(), Some("grp-a"));
        assert_eq!(adopted.lock_at.as_deref(), Some("akun-a"));
        assert_eq!(store.all_entries().len(), 2);
        // Sinkron berikutnya tanpa proxy kedua: ditandai stale, tidak dihapus.
        store.apply_group_import("grp-a", &[group_input("1.2.3.4", 8168, "user1")]).unwrap();
        assert_eq!(store.all_entries().len(), 2);
        assert!(store.all_entries().iter().any(|e| e.group_stale));
    }

    #[test]
    fn impor_kelompok_konflik_kelompok_lain_ditolak_tanpa_ubahan() {
        let dir = temp_dir("group-conflict");
        let mut store = ProxyStore::load(&dir);
        store.apply_group_import("grp-a", &[group_input("1.2.3.4", 8168, "user1")]).unwrap();
        let before = store.all_entries().len();
        let err = store
            .apply_group_import("grp-b", &[group_input("1.2.3.4", 8168, "user1")])
            .unwrap_err();
        assert!(err.contains("kelompok lain"), "{err}");
        assert_eq!(store.all_entries().len(), before);
        assert_eq!(store.all_entries()[0].group_id.as_deref(), Some("grp-a"));
    }

    #[test]
    fn urutan_manual_migrasi_lama_dan_reorder_persisten() {
        let dir = temp_dir("sort-order");
        // Data lama tanpa sortOrder: urutan file dipertahankan.
        let lama: Vec<ProxyEntry> = ["3.3.3.3", "1.1.1.1", "2.2.2.2"]
            .iter()
            .enumerate()
            .map(|(i, host)| ProxyEntry {
                id: format!("lama-{i}"),
                host: host.to_string(),
                port: 1080,
                ..ProxyEntry::default()
            })
            .collect();
        fs::write(dir.join("pool.json"), serde_json::to_string_pretty(&lama).unwrap()).unwrap();
        let mut store = ProxyStore::load(&dir);
        let hosts: Vec<String> = store.list_view().into_iter().map(|v| v.host).collect();
        assert_eq!(hosts, vec!["3.3.3.3", "1.1.1.1", "2.2.2.2"]);
        // Naik: entri kedua ke atas, tersimpan sesudah reload.
        let kedua = store.list_view()[1].id.clone();
        store.reorder(&kedua, -1).unwrap();
        let store = ProxyStore::load(&dir);
        let hosts: Vec<String> = store.list_view().into_iter().map(|v| v.host).collect();
        assert_eq!(hosts, vec!["1.1.1.1", "3.3.3.3", "2.2.2.2"]);
        // Tepi atas naik lagi = no-op; entri baru masuk paling bawah.
        let mut store = store;
        let atas = store.list_view()[0].id.clone();
        store.reorder(&atas, -1).unwrap();
        assert_eq!(store.list_view()[0].host, "1.1.1.1");
        store.add(input("9.9.9.9", 1080)).unwrap().unwrap();
        assert_eq!(store.list_view().last().unwrap().host, "9.9.9.9");
    }

    #[test]
    fn legacy_plain_entry_is_resealed_on_load() {
        let dir = temp_dir("plain-migrate");
        let legacy_pass = format!("plain:{}", crate::secrets::b64_encode(b"rahasia"));
        let entry = ProxyEntry {
            id: "lama-1".into(),
            host: "1.2.3.4".into(),
            port: 1080,
            skema: Scheme::Socks5,
            user: "user".into(),
            pass_enc: Some(legacy_pass),
            negara: "US".into(),
            ..ProxyEntry::default()
        };
        fs::write(dir.join("pool.json"), serde_json::to_string_pretty(&vec![entry]).unwrap()).unwrap();
        let store = ProxyStore::load(&dir);
        #[cfg(windows)]
        {
            let saved = fs::read_to_string(dir.join("pool.json")).unwrap();
            assert!(saved.contains("enc:"), "plain entry must be re-sealed on load: {saved}");
        }
        assert_eq!(store.upstream("lama-1").unwrap().password.as_deref(), Some("rahasia"));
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
    fn password_is_sealed_and_legacy_plain_still_reads() {
        let sealed = seal("rahasia").unwrap();
        #[cfg(windows)]
        assert!(sealed.starts_with("enc:"), "DPAPI seals on Windows: {sealed}");
        assert!(!sealed.contains("rahasia"), "stored value must not be plain text");
        assert_eq!(unseal(&sealed).as_deref(), Some("rahasia"));

        // Old entries written as `plain:<base64>` still decrypt.
        let legacy = format!("plain:{}", crate::secrets::b64_encode(b"lama"));
        assert_eq!(unseal(&legacy).as_deref(), Some("lama"));

        // Tampered / unknown values read as None instead of panicking.
        assert_eq!(unseal("enc:AAAA"), None);
        assert_eq!(unseal("lain"), None);
        assert_eq!(seal(""), None);
    }

    #[test]
    fn reload_keeps_dpapi_password_usable() {
        let dir = temp_dir("sealed-reload");
        {
            let mut store = ProxyStore::load(&dir);
            let entry = store.add(input("7.7.7.7", 1080)).unwrap().unwrap();
            assert_eq!(store.upstream(&entry.id).unwrap().password.as_deref(), Some("rahasia"));
            let saved = fs::read_to_string(dir.join("pool.json")).unwrap();
            #[cfg(windows)]
            assert!(saved.contains("enc:"), "pool.json stores the sealed value");
            #[cfg(not(windows))]
            assert!(!saved.contains("rahasia"), "pool.json never stores plain text");
        }
        let store = ProxyStore::load(&dir);
        let id = store.list_view()[0].id.clone();
        assert_eq!(store.upstream(&id).unwrap().password.as_deref(), Some("rahasia"));
    }
    #[test]
    fn retain_accounts_frees_stale_holds() {
        let dir = temp_dir("retain");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.2.3.4", 1080)).unwrap().unwrap();
        store.assign(&a.id, "hilang", true).unwrap();
        assert_eq!(store.get(&a.id).unwrap().status, Status::Dipegang);
        store.retain_accounts(&["ada".to_string()]).unwrap();
        let entry = store.get(&a.id).unwrap();
        assert_eq!(entry.dipakai, None);
        assert!(entry.dipakai_oleh.is_empty());
        assert_eq!(entry.lock_at, None);
        assert_eq!(entry.status, Status::Bebas);
        // A live holder keeps its hold.
        store.assign(&a.id, "ada", false).unwrap();
        store.retain_accounts(&["ada".to_string()]).unwrap();
        assert_eq!(store.get(&a.id).unwrap().dipakai.as_deref(), Some("ada"));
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
        assert_eq!(entry.status, Status::Bebas);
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
        assert_eq!(entry.status, Status::Bebas);
    }

    #[test]
    fn bad_tag_is_flagged_not_mistaken_for_ok() {
        let dir = temp_dir("badtag");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        store.record_alive(&a.id, "8.8.8.8", "DE", 50);
        let entry = store.get(&a.id).unwrap();
        // Electron classifyProbe: a tag mismatch on a free entry stays `bebas`
        // (a just-pinned tag is only a warning); a held entry keeps its hold.
        assert_eq!(entry.negara, "US");
        assert_eq!(entry.status, Status::Bebas);
        store.assign(&a.id, "akun-1", false).unwrap();
        store.record_alive(&a.id, "8.8.8.8", "DE", 50);
        assert_eq!(store.get(&a.id).unwrap().status, Status::Dipegang);
    }

    #[test]
    fn tag_edit_pins_or_returns_to_auto() {
        let dir = temp_dir("tagedit");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        // Pinning a tag the last probe did not see leaves the country unverified.
        store.update(&a.id, ProxyPatch { negara: Some("de".into()), ..Default::default() }).unwrap();
        let entry = store.get(&a.id).unwrap();
        assert_eq!(entry.negara, "DE");
        assert!(!entry.negara_otomatis);
        assert!(entry.negara_belum_terverifikasi);
        assert_eq!(entry.status, Status::Bebas);

        // A probe that sees the pinned tag confirms it.
        store.record_alive(&a.id, "8.8.8.8", "DE", 50);
        assert!(!store.get(&a.id).unwrap().negara_belum_terverifikasi);

        // Clearing + auto hands the tag back to detection (last seen country).
        store
            .update(&a.id, ProxyPatch { negara: Some(String::new()), auto: Some(true), ..Default::default() })
            .unwrap();
        let entry = store.get(&a.id).unwrap();
        assert!(entry.negara_otomatis);
        assert_eq!(entry.negara, "DE");
    }

    #[test]
    fn lock_patch_binds_and_releases_the_holder() {
        let dir = temp_dir("lockpatch");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        // Nobody holds it: locking is refused (never an orphan lock).
        store.update(&a.id, ProxyPatch { lock: Some(true), ..Default::default() }).unwrap();
        assert!(store.get(&a.id).unwrap().lock_at.is_none());
        store.assign(&a.id, "akun-1", false).unwrap();
        store.update(&a.id, ProxyPatch { lock: Some(true), ..Default::default() }).unwrap();
        let entry = store.get(&a.id).unwrap();
        assert_eq!(entry.lock_at.as_deref(), Some("akun-1"));
        assert!(entry.lock_waktu.is_some());
        store.update(&a.id, ProxyPatch { lock: Some(false), ..Default::default() }).unwrap();
        let entry = store.get(&a.id).unwrap();
        assert!(entry.lock_at.is_none());
        assert!(entry.lock_waktu.is_none());
    }

    #[test]
    fn reachable_keeps_a_bad_tag_and_resets_the_streak() {
        let dir = temp_dir("reachable");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        store.get_mut_for_test(&a.id).status = Status::TagSalah;
        store.get_mut_for_test(&a.id).gagal_berturut = 2;
        let view = store.record_reachable(&a.id, Some("NL")).unwrap();
        assert_eq!(view.status, Status::TagSalah);
        assert_eq!(view.gagal_berturut, 0);
        assert!(view.negara_belum_terverifikasi);
    }

    #[test]
    fn json_export_import_roundtrips_without_bindings() {
        let dir = temp_dir("jsonexport");
        let mut store = ProxyStore::load(&dir);
        let a = store.add(input("1.1.1.1", 1080)).unwrap().unwrap();
        store.assign(&a.id, "akun-1", true).unwrap();
        let file = store.export_json();
        assert_eq!(file.app, "museroom");
        assert_eq!(file.kind, "proxy-pool");
        assert_eq!(file.versi, 1);
        assert_eq!(file.proxies.len(), 1);
        let exported = serde_json::to_value(&file).unwrap();
        assert_eq!(exported["proxies"][0]["pass"], "rahasia");
        assert_eq!(exported["proxies"][0]["negara_otomatis"], false);
        assert!(exported["proxies"][0].get("lockAt").is_none());

        // Import into a fresh pool: added free and unprobed.
        let dir2 = temp_dir("jsonimport");
        let mut other = ProxyStore::load(&dir2);
        let report = other.import_json(&exported).unwrap();
        assert_eq!(report.added.len(), 1);
        assert_eq!(report.added[0].status, Status::Bebas);
        assert!(report.added[0].probe_terakhir.is_none());
        assert!(report.added[0].dipakai.is_none());
        let again = other.import_json(&exported).unwrap();
        assert_eq!(again.duplicates.len(), 1);
        assert_eq!(other.upstream(&report.added[0].id).unwrap().password.as_deref(), Some("rahasia"));

        let bad = other.import_json(&serde_json::json!({ "hello": true })).unwrap();
        assert_eq!(bad.rejected[0].line, 0);
        assert_eq!(bad.rejected[0].reason, "not a proxy pool file");
    }

    #[test]
    fn exit_details_reads_ip_country_and_city() {
        let ipinfo = serde_json::json!({ "ip": "1.2.3.4", "country": "sg", "city": "Singapore" });
        let d = parse_details("ipinfo.io", &ipinfo).unwrap();
        assert_eq!(d.ip, "1.2.3.4");
        assert_eq!(d.country.as_deref(), Some("SG"));
        assert_eq!(d.city.as_deref(), Some("Singapore"));
        let ipwho = serde_json::json!({ "ip": "5.6.7.8", "country_code": "US", "city": "New York", "success": true });
        let d = parse_details("ipwho.is", &ipwho).unwrap();
        assert_eq!((d.country.as_deref(), d.city.as_deref()), (Some("US"), Some("New York")));
        let ipapi = serde_json::json!({ "ip": "9.9.9.9", "location": { "country_code": "JP", "city": "Tokyo" } });
        let d = parse_details("ipapi.is", &ipapi).unwrap();
        assert_eq!((d.country.as_deref(), d.city.as_deref()), (Some("JP"), Some("Tokyo")));
        // A failed ipwho.is answer is ignored; a missing IP gives nothing.
        let bad = serde_json::json!({ "ip": "1.1.1.1", "success": false });
        assert!(parse_details("ipwho.is", &bad).is_none());
        assert!(parse_details("ipinfo.io", &serde_json::json!({ "country": "SG" })).is_none());
    }

    #[test]
    fn iso_time_is_well_formed() {
        // 2026-12-18T00:00:00Z
        assert_eq!(civil_from_unix(1_797_552_000), (2026, 12, 18, 0, 0, 0));
        assert_eq!(civil_from_unix(0), (1970, 1, 1, 0, 0, 0));
    }
}
