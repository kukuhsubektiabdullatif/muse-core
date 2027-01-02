//! Profil VPN WireGuard — jalur global opsional di atas proxy per akun.
//!
//! Persisted in `vps.json` (atomic write like `accounts.json`/`pool.json`):
//! profiles plus the selected profile, "required" (block Muse until the
//! tunnel is online) and "autoConnect" (keep the tunnel alive in the
//! background). Satu-satunya mode adalah WireGuard: isi .conf Proton
//! utuh disegel DPAPI (`enc:<base64>`, lihat `secrets.rs`) dan tidak
//! pernah keluar ke UI (UI hanya melihat `hasSecret` + endpoint).
//! Profil lama non-WireGuard dari versi sebelum 1.2.0 dibuang saat muat.

use crate::secrets::{seal, unseal};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_NAME: usize = 60;
const MAX_SECRET: usize = crate::wireguard::MAX_CONF_LEN;

/// Mode profil VPN. Hanya WireGuard; nilai lama lain terbaca sebagai
/// `Legacy` lalu dibuang saat muat (tidak pernah ditawarkan lagi).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VpsMode {
    Wireguard,
    #[serde(other)]
    Legacy,
}

impl Default for VpsMode {
    fn default() -> Self {
        VpsMode::Wireguard
    }
}

/// Stored profile. `secret_enc` never goes to the renderer.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VpsProfile {
    pub id: String,
    pub name: String,
    pub mode: VpsMode,
    /// Endpoint host dari .conf (tampilan saja; .conf tersegel yang dipakai).
    pub host: String,
    /// Endpoint port dari .conf.
    pub port: u16,
    /// Local SOCKS port; `0` = pick a free port automatically.
    pub local_port: u16,
    /// `enc:<base64>` (DPAPI) or legacy `plain:<base64>`.
    pub secret_enc: Option<String>,
    /// Account that locked this VPS to itself (never offered to other accounts).
    pub lock_at: Option<String>,
    /// When the lock was turned on (ISO).
    pub lock_waktu: Option<String>,
    /// Account ids currently using this VPS (unlocked VPS may be shared freely).
    pub dipakai_oleh: Vec<String>,
    /// Latest/primary account using it (for the lock toggle like the pool).
    pub dipakai: Option<String>,
    /// ISO country of the VPS exit (e.g. `SG`): the default timezone of
    /// accounts routed through it. Empty = unknown.
    pub negara: String,
    /// True when `negara` was filled from the exit IP (tunnel online / exit IP
    /// test), so a later detection may update it. False = typed by the user.
    pub negara_otomatis: bool,
}

impl Default for VpsProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            mode: VpsMode::Wireguard,
            host: String::new(),
            port: 51820,
            local_port: 0,
            secret_enc: None,
            lock_at: None,
            lock_waktu: None,
            dipakai_oleh: Vec::new(),
            dipakai: None,
            negara: String::new(),
            negara_otomatis: false,
        }
    }
}

/// Profile as seen by the renderer: no stored secret.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VpsProfileView {
    pub id: String,
    pub name: String,
    pub mode: VpsMode,
    pub host: String,
    pub port: u16,
    pub local_port: u16,
    /// A secret is stored (the value itself never leaves the core).
    pub has_secret: bool,
    pub lock_at: Option<String>,
    pub lock_waktu: Option<String>,
    pub dipakai_oleh: Vec<String>,
    pub dipakai: Option<String>,
    /// ISO country of the VPS exit (empty = unknown): default timezone.
    pub negara: String,
    /// `negara` was auto-detected from the exit IP (not typed by the user).
    pub negara_otomatis: bool,
}

/// Whole persisted state, and the shape the UI receives.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct VpsState {
    pub profiles: Vec<VpsProfile>,
    /// Selected profile id (`None` = no profile picked yet).
    pub selected: Option<String>,
    /// Block Muse while the tunnel is not online.
    pub required: bool,
    /// Connect automatically and stay alive in the background.
    pub auto_connect: bool,
}

/// State as seen by the renderer: profiles without secrets.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VpsStateView {
    pub profiles: Vec<VpsProfileView>,
    pub selected: Option<String>,
    pub required: bool,
    pub auto_connect: bool,
}

/// Profile form input from the UI. `id` absent/empty = create a new profile.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VpsInput {
    pub id: Option<String>,
    pub name: String,
    pub mode: VpsMode,
    pub local_port: u16,
    /// ISO country of the VPN exit (2 letters, empty = unknown). Only used as
    /// the default timezone for accounts routed through this profile.
    #[serde(default)]
    pub negara: String,
}

/// Validates and normalizes a profile form. Returns the cleaned values.
struct CleanInput {
    name: String,
    host: String,
    port: u16,
    local_port: u16,
    negara: String,
}

fn validate_country(raw: &str) -> Result<String, String> {
    let negara = raw.trim().to_uppercase();
    if !negara.is_empty() && (negara.len() != 2 || !negara.chars().all(|c| c.is_ascii_alphabetic())) {
        return Err("kode negara harus 2 huruf (mis. JP) atau kosong".into());
    }
    Ok(negara)
}

/// Nama + negara dari form, endpoint dari .conf yang divalidasi.
fn validate(input: &VpsInput, conf: &str) -> Result<CleanInput, String> {
    let name = input.name.trim().to_string();
    let name_len = name.chars().count();
    if name_len == 0 || name_len > MAX_NAME {
        return Err(format!("nama profil harus 1-{MAX_NAME} karakter"));
    }
    let info = crate::wireguard::parse_conf(conf).ok_or_else(|| {
        "Berkas ini tidak terbaca sebagai konfigurasi WireGuard (.conf Proton).".to_string()
    })?;
    let (host, port) = crate::wireguard::endpoint_host_port(&info.endpoint);
    Ok(CleanInput {
        name,
        host,
        port,
        local_port: input.local_port,
        negara: validate_country(&input.negara)?,
    })
}

/// Builds an ephemeral profile for a connection test without saving
/// anything. The id is throwaway so the test tunnel never touches a
/// real profile or its bindings.
pub fn test_profile(input: &VpsInput, secret: Option<&str>) -> Result<VpsProfile, String> {
    let conf = secret.map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| {
        "Tempel atau pilih file .conf WireGuard dulu.".to_string()
    })?;
    let mut input = input.clone();
    if input.name.trim().is_empty() {
        input.name = "Tes koneksi".into();
    }
    let clean = validate(&input, conf)?;
    Ok(VpsProfile {
        id: format!("__test__{}", crate::accounts::new_id()),
        name: clean.name,
        mode: VpsMode::Wireguard,
        host: clean.host,
        port: clean.port,
        local_port: 0,
        ..VpsProfile::default()
    })
}

fn view(profile: &VpsProfile) -> VpsProfileView {
    VpsProfileView {
        id: profile.id.clone(),
        name: profile.name.clone(),
        mode: profile.mode,
        host: profile.host.clone(),
        port: profile.port,
        local_port: profile.local_port,
        has_secret: profile.secret_enc.is_some(),
        lock_at: profile.lock_at.clone(),
        lock_waktu: profile.lock_waktu.clone(),
        dipakai_oleh: profile.dipakai_oleh.clone(),
        dipakai: profile.dipakai.clone(),
        negara: profile.negara.clone(),
        negara_otomatis: profile.negara_otomatis,
    }
}

pub struct VpsStore {
    file: PathBuf,
    state: VpsState,
}

impl VpsStore {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("vps.json");
        // A missing or corrupt file must never panic or block startup: fall
        // back to an empty state and leave the broken file untouched until
        // the user saves something.
        let mut state = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<VpsState>(&text).ok())
            .unwrap_or_default();

        // Drop references to a selected profile that does not exist (hand-
        // edited or partially written file), and duplicate ids.
        let mut seen: Vec<String> = Vec::new();
        state.profiles.retain(|p| {
            // Profil lama non-WireGuard (sebelum 1.2.0) tidak dipertahankan.
            if p.mode != VpsMode::Wireguard || p.id.is_empty() || seen.contains(&p.id) {
                return false;
            }
            seen.push(p.id.clone());
            true
        });
        if state.selected.as_deref().is_some_and(|id| !seen.iter().any(|p| p == id)) {
            state.selected = seen.first().cloned();
        }

        // Re-seal legacy `plain:<base64>` secrets with DPAPI when possible
        // (same migration as `pool.json`).
        let mut changed = false;
        for profile in &mut state.profiles {
            if let Some(stored) = profile.secret_enc.clone() {
                if stored.starts_with("plain:") {
                    if let Some(plain) = unseal(&stored) {
                        let resealed = seal(&plain);
                        if resealed.as_deref().is_some_and(|v| v.starts_with("enc:")) {
                            profile.secret_enc = resealed;
                            changed = true;
                        }
                    }
                }
            }
        }

        let store = Self { file, state };
        if changed {
            let _ = store.save();
        }
        store
    }

    fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        // Atomic write: never a torn vps file.
        let tmp = self.file.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(&self.state)?)?;
        fs::rename(&tmp, &self.file)
    }

    /// Raw stored state (backup export; secrets stay sealed here).
    pub fn raw(&self) -> &VpsState {
        &self.state
    }

    pub fn view(&self) -> VpsStateView {
        VpsStateView {
            profiles: self.state.profiles.iter().map(view).collect(),
            selected: self.state.selected.clone(),
            required: self.state.required,
            auto_connect: self.state.auto_connect,
        }
    }

    pub fn get(&self, id: &str) -> Option<&VpsProfile> {
        self.state.profiles.iter().find(|p| p.id == id)
    }

    /// Records the country detected from the profile's exit IP (`country` is
    /// an ISO 3166-1 alpha-2 code). An unknown country is filled; an
    /// auto-detected one follows the new value; a country typed by the user is
    /// never overwritten. Returns the new state when something changed.
    pub fn set_detected_country(&mut self, id: &str, country: &str) -> Result<Option<VpsStateView>, String> {
        let code = country.trim().to_uppercase();
        if code.len() != 2 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err("kode negara harus 2 huruf".into());
        }
        let Some(profile) = self.state.profiles.iter_mut().find(|p| p.id == id) else {
            return Ok(None);
        };
        let manual = !profile.negara.is_empty() && !profile.negara_otomatis;
        if manual || (profile.negara == code && profile.negara_otomatis) {
            return Ok(None);
        }
        profile.negara = code;
        profile.negara_otomatis = true;
        self.save().map_err(|e| e.to_string())?;
        Ok(Some(self.view()))
    }

    /// ISO country of a VPS profile (`None` when unknown / no profile).
    pub fn country_of(&self, profile_id: &str) -> Option<String> {
        self.get(profile_id)
            .map(|p| p.negara.trim().to_string())
            .filter(|c| !c.is_empty())
    }

    #[allow(dead_code)]
    pub fn selected_profile(&self) -> Option<&VpsProfile> {
        self.state.selected.as_deref().and_then(|id| self.get(id))
    }

    #[allow(dead_code)]
    pub fn selected(&self) -> Option<&str> {
        self.state.selected.as_deref()
    }

    #[allow(dead_code)]
    pub fn required(&self) -> bool {
        self.state.required
    }

    #[allow(dead_code)]
    pub fn auto_connect(&self) -> bool {
        self.state.auto_connect
    }

    /// Persists the selected profile; used by `vps_connect` when connecting a
    /// specific profile id so the active tunnel matches the selection.
    pub fn select_id(&mut self, id: &str) -> Result<(), String> {
        if self.get(id).is_none() {
            return Err("profil VPN tidak ditemukan".into());
        }
        self.state.selected = Some(id.to_string());
        self.save().map_err(|e| e.to_string())
    }

    /// Creates (no/unknown id) or updates a profile. `secret` adalah isi
    /// .conf WireGuard utuh: kosong saat edit = .conf lama dipertahankan,
    /// terisi = divalidasi lalu disegel DPAPI menggantikan yang lama.
    pub fn save_profile(&mut self, input: &VpsInput, secret: Option<&str>) -> Result<VpsStateView, String> {
        let existing = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(|id| {
                let index = self.state.profiles.iter().position(|p| p.id == id);
                (id.to_string(), index)
            });
        if let Some((_, None)) = &existing {
            return Err("profil VPN tidak ditemukan".into());
        }
        let typed = secret.map(str::trim).filter(|s| !s.is_empty());
        if let Some(conf) = typed {
            if conf.len() > MAX_SECRET {
                return Err("isi .conf terlalu panjang".into());
            }
        }
        let conf = match typed {
            Some(conf) => conf.to_string(),
            None => existing
                .as_ref()
                .and_then(|(_, idx)| *idx)
                .and_then(|i| self.state.profiles[i].secret_enc.as_deref())
                .and_then(unseal)
                .ok_or_else(|| "Tempel atau pilih file .conf WireGuard dulu.".to_string())?,
        };
        let clean = validate(input, &conf)?;
        let sealed = if typed.is_some() {
            Some(seal(&conf).ok_or_else(|| "gagal menyegel .conf di PC ini".to_string())?)
        } else {
            None
        };

        match existing {
            Some((id, Some(index))) => {
                let profile = &mut self.state.profiles[index];
                profile.name = clean.name;
                profile.mode = VpsMode::Wireguard;
                profile.host = clean.host;
                profile.port = clean.port;
                profile.local_port = clean.local_port;
                // A country the user actually changed becomes manual; leaving
                // the (auto-filled) value as it is keeps it auto.
                if clean.negara != profile.negara {
                    profile.negara = clean.negara;
                    profile.negara_otomatis = false;
                }
                if sealed.is_some() {
                    profile.secret_enc = sealed;
                }
                self.state.selected = Some(id);
            }
            Some((_, None)) => unreachable!("sudah ditolak di atas"),
            None => {
                let id = crate::accounts::new_id();
                self.state.profiles.push(VpsProfile {
                    id: id.clone(),
                    name: clean.name,
                    mode: VpsMode::Wireguard,
                    host: clean.host,
                    port: clean.port,
                    local_port: clean.local_port,
                    negara: clean.negara,
                    secret_enc: sealed,
                    ..VpsProfile::default()
                });
                self.state.selected = Some(id);
            }
        }

        self.save().map_err(|e| e.to_string())?;
        Ok(self.view())
    }

    /// Deletes a profile. Refuses while an account still uses or locks it
    /// (same rule as the proxy pool: release it from the account first).
    pub fn delete(&mut self, id: &str) -> Result<VpsStateView, String> {
        let Some(index) = self.state.profiles.iter().position(|p| p.id == id) else {
            return Err("profil VPN tidak ditemukan".into());
        };
        let profile = &self.state.profiles[index];
        if profile.lock_at.is_some() || profile.dipakai.is_some() || !profile.dipakai_oleh.is_empty() {
            return Err("Profil VPN masih dipakai atau dikunci akun. Lepas dulu dari akunnya.".into());
        }
        self.state.profiles.remove(index);
        if self.state.selected.as_deref() == Some(id) {
            self.state.selected = self.state.profiles.first().map(|p| p.id.clone());
        }
        self.save().map_err(|e| e.to_string())?;
        Ok(self.view())
    }

    /// Whether the profile may be given to `account_id`: nobody else locked it.
    /// An unlocked VPS can be shared by as many accounts as the user wants.
    pub fn available_for(&self, profile_id: &str, account_id: &str) -> bool {
        let Some(profile) = self.get(profile_id) else {
            return false;
        };
        !profile.lock_at.as_deref().is_some_and(|a| a != account_id)
    }

    /// Binds an account to a VPS profile (shared by default; `lock` makes it
    /// exclusive to that account). Refused when another account locked it, or
    /// when locking a profile that other accounts are still sharing.
    pub fn assign(&mut self, profile_id: &str, account_id: &str, lock: bool) -> Result<(), String> {
        let index = self
            .state
            .profiles
            .iter()
            .position(|p| p.id == profile_id)
            .ok_or_else(|| "profil VPN tidak ditemukan".to_string())?;
        let profile = &mut self.state.profiles[index];
        if let Some(locked) = profile.lock_at.as_deref() {
            if locked != account_id {
                return Err("held".into());
            }
        }
        if lock && profile.dipakai_oleh.iter().any(|a| a != account_id) {
            return Err("shared".into());
        }
        if lock {
            profile.lock_at = Some(account_id.to_string());
            if profile.lock_waktu.is_none() {
                profile.lock_waktu = Some(crate::proxies::now_iso());
            }
        } else if profile.lock_at.as_deref() == Some(account_id) {
            // Choosing "not locked" releases this account's own lock.
            profile.lock_at = None;
            profile.lock_waktu = None;
        }
        if !profile.dipakai_oleh.iter().any(|a| a == account_id) {
            profile.dipakai_oleh.push(account_id.to_string());
        }
        profile.dipakai = Some(account_id.to_string());
        self.save().map_err(|e| e.to_string())
    }

    /// Locks/unlocks a profile from the VPS table. Locking needs a single
    /// holder; a shared profile must be released to one account first.
    pub fn set_lock(&mut self, id: &str, lock: bool) -> Result<VpsStateView, String> {
        let profile = self
            .state
            .profiles
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| "profil VPN tidak ditemukan".to_string())?;
        if lock {
            if profile.lock_at.is_none() {
                if profile.dipakai_oleh.len() > 1 {
                    return Err(
                        "VPN ini dipakai lebih dari satu akun. Lepas dari akun lain dulu untuk mengunci."
                            .into(),
                    );
                }
                let holder = profile
                    .dipakai
                    .clone()
                    .or_else(|| profile.dipakai_oleh.first().cloned())
                    .ok_or_else(|| "VPN belum dipakai akun, tidak bisa dikunci.".to_string())?;
                profile.lock_at = Some(holder);
                profile.lock_waktu = Some(crate::proxies::now_iso());
            }
        } else {
            profile.lock_at = None;
            profile.lock_waktu = None;
        }
        self.save().map_err(|e| e.to_string())?;
        Ok(self.view())
    }

    /// Drops an account's binding (and its lock) from every profile.
    pub fn release_account(&mut self, account_id: &str) {
        self.release_account_except(account_id, None);
    }

    /// Drops an account's binding from every profile except `keep`.
    pub fn release_account_except(&mut self, account_id: &str, keep: Option<&str>) {
        let mut changed = false;
        for profile in &mut self.state.profiles {
            if Some(profile.id.as_str()) == keep {
                continue;
            }
            if profile.dipakai_oleh.iter().any(|a| a == account_id) {
                profile.dipakai_oleh.retain(|a| a != account_id);
                changed = true;
            }
            if profile.dipakai.as_deref() == Some(account_id) {
                profile.dipakai = profile.dipakai_oleh.first().cloned();
                changed = true;
            }
            if profile.lock_at.as_deref() == Some(account_id) {
                profile.lock_at = None;
                profile.lock_waktu = None;
                changed = true;
            }
        }
        if changed {
            let _ = self.save();
        }
    }

    /// Removes bindings that point at accounts that no longer exist.
    pub fn retain_accounts(&mut self, valid_ids: &[String]) -> std::io::Result<()> {
        let mut changed = false;
        for profile in &mut self.state.profiles {
            let stale = |id: &str| !valid_ids.iter().any(|v| v == id);
            let before = (
                profile.dipakai.clone(),
                profile.dipakai_oleh.clone(),
                profile.lock_at.clone(),
                profile.lock_waktu.clone(),
            );
            if profile.dipakai.as_deref().is_some_and(stale) {
                profile.dipakai = None;
            }
            profile.dipakai_oleh.retain(|a| !stale(a));
            if profile.lock_at.as_deref().is_some_and(stale) {
                profile.lock_at = None;
                profile.lock_waktu = None;
            }
            if profile.dipakai.is_none() {
                profile.dipakai = profile.dipakai_oleh.first().cloned();
            }
            if before
                != (
                    profile.dipakai.clone(),
                    profile.dipakai_oleh.clone(),
                    profile.lock_at.clone(),
                    profile.lock_waktu.clone(),
                )
            {
                changed = true;
            }
        }
        if changed {
            self.save()?;
        }
        Ok(())
    }

    /// Selects a profile (or clears the selection with `None`).
    pub fn select(&mut self, id: Option<&str>) -> Result<VpsStateView, String> {
        match id.map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => {
                if self.get(id).is_none() {
                    return Err("profil VPN tidak ditemukan".into());
                }
                self.state.selected = Some(id.to_string());
            }
            None => self.state.selected = None,
        }
        self.save().map_err(|e| e.to_string())?;
        Ok(self.view())
    }

    pub fn set_required(&mut self, enabled: bool) -> Result<VpsStateView, String> {
        self.state.required = enabled;
        self.save().map_err(|e| e.to_string())?;
        Ok(self.view())
    }

    pub fn set_auto_connect(&mut self, enabled: bool) -> Result<VpsStateView, String> {
        self.state.auto_connect = enabled;
        self.save().map_err(|e| e.to_string())?;
        Ok(self.view())
    }

    /// Drops a profile's stored secret (password). Other fields stay.
    pub fn clear_secret(&mut self, id: &str) -> Result<VpsStateView, String> {
        let profile = self
            .state
            .profiles
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| "profil VPN tidak ditemukan".to_string())?;
        profile.secret_enc = None;
        self.save().map_err(|e| e.to_string())?;
        Ok(self.view())
    }

    /// Decrypted secret for the tunnel runner (never exposed to the UI).
    #[allow(dead_code)]
    pub fn secret(&self, id: &str) -> Option<String> {
        self.get(id).and_then(|p| p.secret_enc.as_deref()).and_then(unseal)
    }

    #[allow(dead_code)]
    pub fn has_secret(&self, id: &str) -> bool {
        self.get(id).is_some_and(|p| p.secret_enc.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONF: &str = crate::wireguard::tests::DUMMY_CONF;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("museroom-vpn-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn wg_input(name: &str) -> VpsInput {
        VpsInput {
            id: None,
            name: name.into(),
            mode: VpsMode::Wireguard,
            local_port: 0,
            negara: String::new(),
        }
    }

    #[test]
    fn save_load_roundtrip_and_settings_persist() {
        let dir = temp_dir("roundtrip");
        let mut store = VpsStore::load(&dir);
        let state = store.save_profile(&wg_input("VPN Jepang"), Some(CONF)).unwrap();
        assert_eq!(state.profiles.len(), 1);
        let id = state.profiles[0].id.clone();
        assert_eq!(state.selected.as_deref(), Some(id.as_str()));
        assert!(state.profiles[0].has_secret);
        // Endpoint tampilan diambil dari .conf.
        assert_eq!(state.profiles[0].host, "jp-free-01.protonvpn.net");
        assert_eq!(state.profiles[0].port, 51820);
        assert_eq!(store.secret(&id).as_deref(), Some(CONF.trim()));

        store.set_required(true).unwrap();
        store.set_auto_connect(true).unwrap();
        drop(store);

        let reloaded = VpsStore::load(&dir);
        let view = reloaded.view();
        assert_eq!(view.profiles.len(), 1);
        assert_eq!(view.profiles[0].name, "VPN Jepang");
        assert_eq!(view.selected.as_deref(), Some(id.as_str()));
        assert!(view.required);
        assert!(view.auto_connect);
        assert_eq!(reloaded.secret(&id).as_deref(), Some(CONF.trim()));
    }

    #[test]
    fn conf_is_sealed_and_never_listed() {
        let dir = temp_dir("sealed");
        let mut store = VpsStore::load(&dir);
        let state = store.save_profile(&wg_input("VPN"), Some(CONF)).unwrap();
        let raw = fs::read_to_string(dir.join("vps.json")).unwrap();
        assert!(!raw.contains("PrivateKey"), "conf must not be stored in clear");
        #[cfg(windows)]
        assert!(raw.contains("enc:"), "DPAPI seals on Windows");
        let json = serde_json::to_string(&state).unwrap();
        assert!(!json.contains("PrivateKey"), "conf must not reach the renderer");
        assert!(!json.contains("secretEnc"), "no sealed field in view: {json}");
    }

    #[test]
    fn update_keeps_conf_until_replaced_or_cleared() {
        let dir = temp_dir("update-secret");
        let mut store = VpsStore::load(&dir);
        let state = store.save_profile(&wg_input("VPN"), Some(CONF)).unwrap();
        let id = state.profiles[0].id.clone();

        // Edit nama tanpa .conf baru: .conf lama dipertahankan.
        let mut edit = wg_input("VPN Baru");
        edit.id = Some(id.clone());
        store.save_profile(&edit, None).unwrap();
        assert_eq!(store.secret(&id).as_deref(), Some(CONF.trim()));
        store.save_profile(&edit, Some("")).unwrap();
        assert_eq!(store.secret(&id).as_deref(), Some(CONF.trim()));

        // .conf rusak ditolak, yang lama tidak berubah.
        assert!(store.save_profile(&edit, Some("bukan conf")).is_err());
        assert_eq!(store.secret(&id).as_deref(), Some(CONF.trim()));

        let cleared = store.clear_secret(&id).unwrap();
        assert!(!cleared.profiles[0].has_secret);
        assert_eq!(store.secret(&id), None);
        assert!(!store.has_secret(&id));
    }

    #[test]
    fn delete_selected_falls_back_to_remaining_profile() {
        let dir = temp_dir("delete");
        let mut store = VpsStore::load(&dir);
        let a = store.save_profile(&wg_input("A"), Some(CONF)).unwrap().profiles[0].id.clone();
        let b = store.save_profile(&wg_input("B"), Some(CONF)).unwrap().profiles[1].id.clone();
        store.select(Some(&b)).unwrap();
        let after = store.delete(&b).unwrap();
        assert_eq!(after.profiles.len(), 1);
        assert_eq!(after.selected.as_deref(), Some(a.as_str()));
        let empty = store.delete(&a).unwrap();
        assert!(empty.profiles.is_empty());
        assert_eq!(empty.selected, None);
        assert!(store.delete(&a).is_err());
    }

    #[test]
    fn binding_is_shared_unless_locked() {
        let dir = temp_dir("bindings");
        let mut store = VpsStore::load(&dir);
        let id = store.save_profile(&wg_input("Jepang"), Some(CONF)).unwrap().profiles[0].id.clone();
        store.assign(&id, "akun-1", false).unwrap();
        store.assign(&id, "akun-2", false).unwrap();
        let view = store.view();
        assert_eq!(view.profiles[0].dipakai_oleh, vec!["akun-1", "akun-2"]);
        assert!(store.available_for(&id, "akun-3"));
        assert!(store.set_lock(&id, true).is_err());
        store.release_account("akun-2");
        store.set_lock(&id, true).unwrap();
        assert_eq!(store.view().profiles[0].lock_at.as_deref(), Some("akun-1"));
        assert!(!store.available_for(&id, "akun-2"));
        assert!(store.available_for(&id, "akun-1"));
        assert!(store.assign(&id, "akun-2", false).is_err());
        assert!(store.delete(&id).is_err());
        store.release_account("akun-1");
        let profile = &store.view().profiles[0];
        assert_eq!(profile.lock_at, None);
        assert!(profile.dipakai_oleh.is_empty());
        assert!(store.delete(&id).is_ok());
        let _ = dir;
    }

    #[test]
    fn exit_country_is_detected_without_overwriting_manual() {
        let dir = temp_dir("detect-country");
        let mut store = VpsStore::load(&dir);
        let id = store.save_profile(&wg_input("Jepang"), Some(CONF)).unwrap().profiles[0].id.clone();
        let view = store.set_detected_country(&id, "jp").unwrap().unwrap();
        let p = &view.profiles[0];
        assert_eq!((p.negara.as_str(), p.negara_otomatis), ("JP", true));
        assert!(store.set_detected_country(&id, "JP").unwrap().is_none());
        let view = store.set_detected_country(&id, "SG").unwrap().unwrap();
        assert_eq!((view.profiles[0].negara.as_str(), view.profiles[0].negara_otomatis), ("SG", true));
        let mut input = wg_input("Jepang");
        input.id = Some(id.clone());
        input.negara = "US".into();
        let view = store.save_profile(&input, None).unwrap();
        assert_eq!((view.profiles[0].negara.as_str(), view.profiles[0].negara_otomatis), ("US", false));
        assert!(store.set_detected_country(&id, "SG").unwrap().is_none());
        assert_eq!(store.view().profiles[0].negara, "US");
        let view = store.save_profile(&input, None).unwrap();
        assert!(!view.profiles[0].negara_otomatis);
        assert!(store.set_detected_country(&id, "SGP").is_err());
        assert!(store.set_detected_country("tidak-ada", "SG").unwrap().is_none());
    }

    #[test]
    fn validation_rules() {
        let dir = temp_dir("validation");
        let mut store = VpsStore::load(&dir);
        assert!(store.save_profile(&wg_input("   "), Some(CONF)).is_err(), "empty name");
        assert!(store.save_profile(&wg_input(&"x".repeat(61)), Some(CONF)).is_err(), "name too long");
        assert!(store.save_profile(&wg_input(&"x".repeat(60)), Some(CONF)).is_ok());
        // Profil baru wajib .conf valid.
        assert!(store.save_profile(&wg_input("Tanpa conf"), None).is_err());
        assert!(store.save_profile(&wg_input("Conf rusak"), Some("halo")).is_err());
        // Kode negara.
        let mut jp = wg_input("JP");
        jp.negara = " jp ".into();
        let saved = store.save_profile(&jp, Some(CONF)).unwrap();
        let view = saved.profiles.iter().find(|p| p.name == "JP").unwrap();
        assert_eq!(view.negara, "JP");
        let mut bad_country = wg_input("Bad");
        bad_country.negara = "JPN".into();
        assert!(store.save_profile(&bad_country, Some(CONF)).is_err());
        bad_country.negara = "J1".into();
        assert!(store.save_profile(&bad_country, Some(CONF)).is_err());
        // Unknown id on update is refused.
        let mut missing = wg_input("Missing");
        missing.id = Some("tidak-ada".into());
        assert!(store.save_profile(&missing, Some(CONF)).is_err());
    }

    #[test]
    fn corrupt_file_tolerated_and_legacy_profiles_dropped() {
        let dir = temp_dir("corrupt");
        fs::write(dir.join("vps.json"), "{ ini bukan json").unwrap();
        let mut store = VpsStore::load(&dir);
        assert!(store.view().profiles.is_empty());
        assert!(!store.view().required);
        assert!(store.save_profile(&wg_input("Baru"), Some(CONF)).is_ok());
        let reloaded = VpsStore::load(&dir);
        assert_eq!(reloaded.view().profiles.len(), 1);

        // Profil lama non-WireGuard dibuang, yang WireGuard dipertahankan,
        // pilihan basi dibersihkan.
        fs::write(
            dir.join("vps.json"),
            r#"{"selected":"hilang","profiles":[
                {"id":"lama","name":"Lama","mode":"ssh","host":"1.2.3.4","port":22,"user":"root"},
                {"id":"wg","name":"Jepang","mode":"wireguard","host":"jp.example.com","port":51820}
            ]}"#,
        )
        .unwrap();
        let healed = VpsStore::load(&dir);
        let view = healed.view();
        assert_eq!(view.profiles.len(), 1);
        assert_eq!(view.profiles[0].id, "wg");
        assert_eq!(view.profiles[0].mode, VpsMode::Wireguard);
        assert_eq!(view.selected.as_deref(), Some("wg"));
    }

    #[test]
    fn legacy_plain_secret_is_resealed_on_load() {
        let dir = temp_dir("plain-migrate");
        let legacy = format!("plain:{}", crate::secrets::b64_encode(b"rahasia"));
        let state = VpsState {
            profiles: vec![VpsProfile {
                id: "lama".into(),
                name: "Lama".into(),
                host: "jp.example.com".into(),
                secret_enc: Some(legacy),
                ..VpsProfile::default()
            }],
            selected: Some("lama".into()),
            ..VpsState::default()
        };
        fs::write(dir.join("vps.json"), serde_json::to_string(&state).unwrap()).unwrap();
        let store = VpsStore::load(&dir);
        assert_eq!(store.secret("lama").as_deref(), Some("rahasia"));
        #[cfg(windows)]
        {
            let raw = fs::read_to_string(dir.join("vps.json")).unwrap();
            assert!(raw.contains("enc:"), "plain secret must be re-sealed on load: {raw}");
        }
    }
}
