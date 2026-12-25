//! VPS profiles — the global optional route above the per-account proxy pool.
//!
//! Persisted in `vps.json` (atomic write like `accounts.json`/`pool.json`):
//! profiles plus the selected profile, "required" (block Muse until the tunnel
//! is online) and "autoConnect" (keep the tunnel alive in the background).
//! Secrets (SSH/proxy passwords) are sealed through `secrets.rs` (DPAPI,
//! `enc:<base64>`) and never leave the core: the UI only sees `hasSecret`.
//! SSH private keys are stored as a file path, not copied.

use crate::secrets::{seal, unseal};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_NAME: usize = 60;
const MAX_HOST: usize = 255;
const MAX_USER: usize = 64;
const MAX_KEY_PATH: usize = 1024;
const MAX_SECRET: usize = 512;

/// Connection mode, same ids as Gemuse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VpsMode {
    /// SSH tunnel via `ssh.exe -D 127.0.0.1:<local>` (default, port 22).
    Ssh,
    /// Direct SOCKS5 proxy (port 1080).
    Socks,
    /// Direct HTTP proxy (port 8080).
    Http,
    /// VLESS tunnel via `xray.exe` (port 443).
    Vless,
    /// VMess tunnel via `xray.exe` (port 443).
    Vmess,
}

impl Default for VpsMode {
    fn default() -> Self {
        VpsMode::Ssh
    }
}

impl VpsMode {
    /// Default server port when the mode is chosen (Gemuse: 22/1080/8080/443).
    #[allow(dead_code)]
    pub fn default_port(self) -> u16 {
        match self {
            VpsMode::Ssh => 22,
            VpsMode::Socks => 1080,
            VpsMode::Http => 8080,
            VpsMode::Vless | VpsMode::Vmess => 443,
        }
    }

    pub fn is_xray(self) -> bool {
        matches!(self, VpsMode::Vless | VpsMode::Vmess)
    }

    pub fn label(self) -> &'static str {
        match self {
            VpsMode::Ssh => "SSH",
            VpsMode::Socks => "SOCKS5",
            VpsMode::Http => "HTTP",
            VpsMode::Vless => "VLESS",
            VpsMode::Vmess => "VMess",
        }
    }
}

/// SSH authentication (only meaningful for `VpsMode::Ssh`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VpsAuth {
    /// Password via `SSH_ASKPASS`.
    Password,
    /// Private key file (`-i <keyPath>`).
    Key,
    /// `ssh-agent` (no key or password).
    Agent,
}

impl Default for VpsAuth {
    fn default() -> Self {
        VpsAuth::Password
    }
}

/// Stored profile. `secret_enc` never goes to the renderer.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VpsProfile {
    pub id: String,
    pub name: String,
    pub mode: VpsMode,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: VpsAuth,
    /// Path to the SSH private key file (not copied).
    pub key_path: String,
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
            mode: VpsMode::Ssh,
            host: String::new(),
            port: 22,
            user: String::new(),
            auth: VpsAuth::Password,
            key_path: String::new(),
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
    pub user: String,
    pub auth: VpsAuth,
    pub key_path: String,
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
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: VpsAuth,
    pub key_path: String,
    pub local_port: u16,
    /// ISO country of the VPS exit (2 letters, empty = unknown). Only used as
    /// the default timezone for accounts routed through this profile.
    #[serde(default)]
    pub negara: String,
}

/// Validates and normalizes a profile form. Returns the cleaned values.
struct CleanInput {
    name: String,
    mode: VpsMode,
    host: String,
    port: u16,
    user: String,
    auth: VpsAuth,
    key_path: String,
    local_port: u16,
    negara: String,
}

fn validate(input: &VpsInput) -> Result<CleanInput, String> {
    let name = input.name.trim().to_string();
    let name_len = name.chars().count();
    if name_len == 0 || name_len > MAX_NAME {
        return Err(format!("nama profil harus 1-{MAX_NAME} karakter"));
    }

    let host = input.host.trim().to_lowercase();
    if host.is_empty() {
        return Err("host wajib diisi".into());
    }
    if host.chars().count() > MAX_HOST || !valid_host(&host) {
        return Err("host tidak valid".into());
    }

    if input.port == 0 {
        return Err("port harus 1-65535".into());
    }

    let user = input.user.trim().to_string();
    if input.mode == VpsMode::Ssh && user.is_empty() {
        return Err("username SSH wajib diisi".into());
    }
    if user.chars().count() > MAX_USER {
        return Err(format!("username maksimal {MAX_USER} karakter"));
    }
    if user.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("username tidak boleh mengandung spasi".into());
    }

    let key_path = input.key_path.trim().to_string();
    if input.mode == VpsMode::Ssh && input.auth == VpsAuth::Key {
        if key_path.is_empty() {
            return Err("file private key wajib dipilih".into());
        }
        if key_path.chars().count() > MAX_KEY_PATH {
            return Err("path private key terlalu panjang".into());
        }
        if !Path::new(&key_path).is_file() {
            return Err("file private key tidak ditemukan".into());
        }
    }

    let negara = input.negara.trim().to_uppercase();
    if !negara.is_empty() && (negara.len() != 2 || !negara.chars().all(|c| c.is_ascii_alphabetic())) {
        return Err("kode negara harus 2 huruf (mis. SG) atau kosong".into());
    }

    Ok(CleanInput {
        name,
        mode: input.mode,
        host,
        port: input.port,
        user,
        auth: input.auth,
        key_path,
        local_port: input.local_port,
        negara,
    })
}

fn validate_country(raw: &str) -> Result<String, String> {
    let negara = raw.trim().to_uppercase();
    if !negara.is_empty() && (negara.len() != 2 || !negara.chars().all(|c| c.is_ascii_alphabetic())) {
        return Err("kode negara harus 2 huruf (mis. SG) atau kosong".into());
    }
    Ok(negara)
}

fn validate_xray(input: &VpsInput, parsed: &crate::xray::ParsedLink) -> Result<CleanInput, String> {
    let typed = input.name.trim();
    let name = if !typed.is_empty() {
        typed.to_string()
    } else if !parsed.name.is_empty() {
        parsed.name.clone()
    } else {
        input.mode.label().to_string()
    };
    let name_len = name.chars().count();
    if name_len == 0 || name_len > MAX_NAME {
        return Err(format!("nama profil harus 1-{MAX_NAME} karakter"));
    }
    let negara = validate_country(&input.negara)?;
    Ok(CleanInput {
        name,
        mode: input.mode,
        host: parsed.display_host.clone(),
        port: parsed.port,
        user: String::new(),
        auth: VpsAuth::Password,
        key_path: String::new(),
        local_port: input.local_port,
        negara,
    })
}

/// Builds an ephemeral profile for "Tes koneksi" without saving anything.
/// Validated with the same rules as `save_profile`; the id is throwaway so the
/// test tunnel never touches a real profile or its bindings.
pub fn test_profile(input: &VpsInput, secret: Option<&str>) -> Result<VpsProfile, String> {
    if input.mode.is_xray() {
        let parsed = crate::xray::parse_link(input.mode, secret.unwrap_or(""))?;
        let clean = validate_xray(input, &parsed)?;
        return Ok(VpsProfile {
            id: format!("__test__{}", crate::accounts::new_id()),
            name: clean.name,
            mode: clean.mode,
            host: clean.host,
            port: clean.port,
            local_port: 0,
            ..VpsProfile::default()
        });
    }
    let mut input = input.clone();
    if input.name.trim().is_empty() {
        input.name = "Tes koneksi".into();
    }
    let clean = validate(&input)?;
    Ok(VpsProfile {
        id: format!("__test__{}", crate::accounts::new_id()),
        name: clean.name,
        mode: clean.mode,
        host: clean.host,
        port: clean.port,
        user: clean.user,
        auth: clean.auth,
        key_path: clean.key_path,
        local_port: 0,
        ..VpsProfile::default()
    })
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

fn view(profile: &VpsProfile) -> VpsProfileView {
    VpsProfileView {
        id: profile.id.clone(),
        name: profile.name.clone(),
        mode: profile.mode,
        host: profile.host.clone(),
        port: profile.port,
        user: profile.user.clone(),
        auth: profile.auth,
        key_path: profile.key_path.clone(),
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
            if p.id.is_empty() || seen.contains(&p.id) {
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
            return Err("profil VPS tidak ditemukan".into());
        }
        self.state.selected = Some(id.to_string());
        self.save().map_err(|e| e.to_string())
    }

    /// Creates (no/unknown id) or updates a profile. `secret`: `None` or an
    /// empty string keeps the stored secret; a non-empty value seals the new
    /// password/link (use `clear_secret` to drop it).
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

        let (clean, sealed) = if input.mode.is_xray() {
            let typed = secret.map(str::trim).filter(|s| !s.is_empty());
            match typed {
                Some(raw) => {
                    let parsed = crate::xray::parse_link(input.mode, raw)?;
                    let clean = validate_xray(input, &parsed)?;
                    (clean, seal(&parsed.raw))
                }
                None => {
                    let stored = existing
                        .as_ref()
                        .and_then(|(_, idx)| *idx)
                        .and_then(|i| self.state.profiles[i].secret_enc.as_deref())
                        .and_then(unseal)
                        .ok_or_else(|| format!("tautan {} wajib diisi", input.mode.label()))?;
                    let parsed = crate::xray::parse_link(input.mode, &stored)?;
                    let clean = validate_xray(input, &parsed)?;
                    (clean, None)
                }
            }
        } else {
            let clean = validate(input)?;
            if let Some(secret) = secret {
                if secret.chars().count() > MAX_SECRET {
                    return Err("password terlalu panjang".into());
                }
            }
            let sealed = secret.filter(|s| !s.is_empty()).and_then(seal);
            (clean, sealed)
        };

        match existing {
            Some((id, Some(index))) => {
                let profile = &mut self.state.profiles[index];
                profile.name = clean.name;
                profile.mode = clean.mode;
                profile.host = clean.host;
                profile.port = clean.port;
                profile.user = clean.user;
                profile.auth = clean.auth;
                profile.key_path = clean.key_path;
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
            Some((_, None)) => return Err("profil VPS tidak ditemukan".into()),
            None => {
                let id = crate::accounts::new_id();
                self.state.profiles.push(VpsProfile {
                    id: id.clone(),
                    name: clean.name,
                    mode: clean.mode,
                    host: clean.host,
                    port: clean.port,
                    user: clean.user,
                    auth: clean.auth,
                    key_path: clean.key_path,
                    local_port: clean.local_port,
                    negara: clean.negara,
                    secret_enc: sealed,
                    ..VpsProfile::default()
                });
                // The profile just saved becomes the selected one (the VPS
                // screen has no separate "select" step: connect/auto-connect
                // and the required-gate banner follow the last saved profile).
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
            return Err("profil VPS tidak ditemukan".into());
        };
        let profile = &self.state.profiles[index];
        if profile.lock_at.is_some() || profile.dipakai.is_some() || !profile.dipakai_oleh.is_empty() {
            return Err("Profil VPS masih dipakai atau dikunci akun. Lepas dulu dari akunnya.".into());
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
            .ok_or_else(|| "profil VPS tidak ditemukan".to_string())?;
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
            .ok_or_else(|| "profil VPS tidak ditemukan".to_string())?;
        if lock {
            if profile.lock_at.is_none() {
                if profile.dipakai_oleh.len() > 1 {
                    return Err(
                        "VPS ini dipakai lebih dari satu akun. Lepas dari akun lain dulu untuk mengunci."
                            .into(),
                    );
                }
                let holder = profile
                    .dipakai
                    .clone()
                    .or_else(|| profile.dipakai_oleh.first().cloned())
                    .ok_or_else(|| "VPS belum dipakai akun, tidak bisa dikunci.".to_string())?;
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
                    return Err("profil VPS tidak ditemukan".into());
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
            .ok_or_else(|| "profil VPS tidak ditemukan".to_string())?;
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

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("musecore-vps-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn ssh_input(name: &str) -> VpsInput {
        VpsInput {
            id: None,
            name: name.into(),
            mode: VpsMode::Ssh,
            host: "203.0.113.10".into(),
            port: 22,
            user: "root".into(),
            auth: VpsAuth::Password,
            key_path: String::new(),
            local_port: 0,
            negara: String::new(),
        }
    }

    #[test]
    fn save_load_roundtrip_and_settings_persist() {
        let dir = temp_dir("roundtrip");
        let mut store = VpsStore::load(&dir);
        let state = store.save_profile(&ssh_input("VPS Tokyo"), Some("s3cret")).unwrap();
        assert_eq!(state.profiles.len(), 1);
        let id = state.profiles[0].id.clone();
        assert_eq!(state.selected.as_deref(), Some(id.as_str()));
        assert!(state.profiles[0].has_secret);
        assert_eq!(store.secret(&id).as_deref(), Some("s3cret"));

        store.set_required(true).unwrap();
        store.set_auto_connect(true).unwrap();
        drop(store);

        let reloaded = VpsStore::load(&dir);
        let view = reloaded.view();
        assert_eq!(view.profiles.len(), 1);
        assert_eq!(view.profiles[0].name, "VPS Tokyo");
        assert_eq!(view.selected.as_deref(), Some(id.as_str()));
        assert!(view.required);
        assert!(view.auto_connect);
        assert_eq!(reloaded.secret(&id).as_deref(), Some("s3cret"));
    }

    #[test]
    fn secret_is_sealed_and_never_listed() {
        let dir = temp_dir("sealed");
        let mut store = VpsStore::load(&dir);
        let state = store.save_profile(&ssh_input("VPS"), Some("rahasia")).unwrap();
        let raw = fs::read_to_string(dir.join("vps.json")).unwrap();
        assert!(!raw.contains("rahasia"), "secret must not be stored in clear: {raw}");
        #[cfg(windows)]
        assert!(raw.contains("enc:"), "DPAPI seals on Windows: {raw}");
        let json = serde_json::to_string(&state).unwrap();
        assert!(!json.contains("rahasia"), "secret must not reach the renderer: {json}");
        assert!(!json.contains("secret"), "no secret field in view: {json}");
    }

    #[test]
    fn update_keeps_secret_until_replaced_or_cleared() {
        let dir = temp_dir("update-secret");
        let mut store = VpsStore::load(&dir);
        let state = store.save_profile(&ssh_input("VPS"), Some("lama")).unwrap();
        let id = state.profiles[0].id.clone();

        // Editing without a new secret keeps the stored one.
        let mut edit = ssh_input("VPS Baru");
        edit.id = Some(id.clone());
        edit.port = 2222;
        store.save_profile(&edit, None).unwrap();
        assert_eq!(store.secret(&id).as_deref(), Some("lama"));

        // Empty string also keeps it.
        store.save_profile(&edit, Some("")).unwrap();
        assert_eq!(store.secret(&id).as_deref(), Some("lama"));

        // A new secret replaces it.
        store.save_profile(&edit, Some("baru")).unwrap();
        assert_eq!(store.secret(&id).as_deref(), Some("baru"));

        // Clearing drops it; hasSecret becomes false.
        let cleared = store.clear_secret(&id).unwrap();
        assert!(!cleared.profiles[0].has_secret);
        assert_eq!(store.secret(&id), None);
        assert!(!store.has_secret(&id));
    }

    #[test]
    fn delete_selected_falls_back_to_remaining_profile() {
        let dir = temp_dir("delete");
        let mut store = VpsStore::load(&dir);
        let a = store.save_profile(&ssh_input("A"), None).unwrap().profiles[0].id.clone();
        let b = store.save_profile(&ssh_input("B"), None).unwrap().profiles[1].id.clone();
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
        let id = store.save_profile(&ssh_input("Tokyo"), None).unwrap().profiles[0].id.clone();
        // Unlocked: two accounts can share one VPS.
        store.assign(&id, "akun-1", false).unwrap();
        store.assign(&id, "akun-2", false).unwrap();
        let view = store.view();
        assert_eq!(view.profiles[0].dipakai_oleh, vec!["akun-1", "akun-2"]);
        assert!(store.available_for(&id, "akun-3"));
        // Lock is refused while shared; release one account first.
        assert!(store.set_lock(&id, true).is_err());
        store.release_account("akun-2");
        store.set_lock(&id, true).unwrap();
        assert_eq!(store.view().profiles[0].lock_at.as_deref(), Some("akun-1"));
        assert!(!store.available_for(&id, "akun-2"));
        assert!(store.available_for(&id, "akun-1"));
        assert!(store.assign(&id, "akun-2", false).is_err());
        // Used/locked profile cannot be deleted.
        assert!(store.delete(&id).is_err());
        // Releasing the lock owner unlocks and frees the profile.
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
        let id = store.save_profile(&ssh_input("Tokyo"), None).unwrap().profiles[0].id.clone();
        // Empty -> filled as auto.
        let view = store.set_detected_country(&id, "jp").unwrap().unwrap();
        let p = &view.profiles[0];
        assert_eq!((p.negara.as_str(), p.negara_otomatis), ("JP", true));
        // Same detected value -> nothing to save.
        assert!(store.set_detected_country(&id, "JP").unwrap().is_none());
        // A new detected value updates an auto-filled country.
        let view = store.set_detected_country(&id, "SG").unwrap().unwrap();
        assert_eq!((view.profiles[0].negara.as_str(), view.profiles[0].negara_otomatis), ("SG", true));
        // A country typed by the user wins over detection.
        let mut input = ssh_input("Tokyo");
        input.id = Some(id.clone());
        input.negara = "US".into();
        let view = store.save_profile(&input, None).unwrap();
        assert_eq!((view.profiles[0].negara.as_str(), view.profiles[0].negara_otomatis), ("US", false));
        assert!(store.set_detected_country(&id, "SG").unwrap().is_none());
        assert_eq!(store.view().profiles[0].negara, "US");
        // Re-saving the same manual country keeps it manual.
        let view = store.save_profile(&input, None).unwrap();
        assert!(!view.profiles[0].negara_otomatis);
        // Invalid codes are refused.
        assert!(store.set_detected_country(&id, "SGP").is_err());
        assert!(store.set_detected_country("tidak-ada", "SG").unwrap().is_none());
    }

    #[test]
    fn validation_rules() {
        let dir = temp_dir("validation");
        let mut store = VpsStore::load(&dir);

        let mut bad = ssh_input("   ");
        assert!(store.save_profile(&bad, None).is_err(), "empty name");
        bad = ssh_input(&"x".repeat(61));
        assert!(store.save_profile(&bad, None).is_err(), "name too long");
        assert!(store.save_profile(&ssh_input(&"x".repeat(60)), None).is_ok());

        let mut bad = ssh_input("host");
        bad.host = "bad host!".into();
        assert!(store.save_profile(&bad, None).is_err(), "invalid host");
        bad.host = "".into();
        assert!(store.save_profile(&bad, None).is_err(), "empty host");
        bad.host = "vps.example.com".into();
        bad.port = 0;
        assert!(store.save_profile(&bad, None).is_err(), "port 0");
        bad.port = 22;
        bad.user = "".into();
        assert!(store.save_profile(&bad, None).is_err(), "ssh user required");

        // Key auth requires an existing file, only for ssh.
        let mut key = ssh_input("key");
        key.auth = VpsAuth::Key;
        key.key_path = "".into();
        assert!(store.save_profile(&key, None).is_err(), "key path required");
        key.key_path = dir.join("tidak-ada.key").to_string_lossy().to_string();
        assert!(store.save_profile(&key, None).is_err(), "key file must exist");
        let key_file = dir.join("id_ed25519");
        fs::write(&key_file, "dummy").unwrap();
        key.key_path = key_file.to_string_lossy().to_string();
        assert!(store.save_profile(&key, None).is_ok());

        // A proxies profile needs no SSH user nor key.
        let mut socks = ssh_input("Socks");
        socks.mode = VpsMode::Socks;
        socks.host = "proxy.example.com".into();
        socks.port = 1080;
        socks.user = "".into();
        socks.auth = VpsAuth::Key;
        socks.key_path = "".into();
        assert!(store.save_profile(&socks, None).is_ok());

        let mut agent = ssh_input("Agent");
        agent.auth = VpsAuth::Agent;
        assert!(store.save_profile(&agent, None).is_ok());

        // Country code: trimmed + upper-cased when valid, refused otherwise.
        let mut sg = ssh_input("SG");
        sg.negara = " sg ".into();
        let saved = store.save_profile(&sg, None).unwrap();
        let view = saved.profiles.iter().find(|p| p.name == "SG").unwrap();
        assert_eq!(view.negara, "SG");
        let mut bad_country = ssh_input("Bad");
        bad_country.negara = "SGP".into();
        assert!(store.save_profile(&bad_country, None).is_err());
        bad_country.negara = "S1".into();
        assert!(store.save_profile(&bad_country, None).is_err());

        // Unknown id on update is refused.
        let mut missing = ssh_input("Missing");
        missing.id = Some("tidak-ada".into());
        assert!(store.save_profile(&missing, None).is_err());
    }

    #[test]
    fn corrupt_or_foreign_file_is_tolerated() {
        let dir = temp_dir("corrupt");
        fs::write(dir.join("vps.json"), "{ ini bukan json").unwrap();
        let mut store = VpsStore::load(&dir);
        assert!(store.view().profiles.is_empty());
        assert!(!store.view().required);
        // Still usable, and saving replaces the broken file.
        assert!(store.save_profile(&ssh_input("Baru"), None).is_ok());
        let reloaded = VpsStore::load(&dir);
        assert_eq!(reloaded.view().profiles.len(), 1);

        // Missing fields and stale selection are healed.
        fs::write(
            dir.join("vps.json"),
            r#"{"selected":"hilang","profiles":[{"id":"a","name":"Lama","host":"1.2.3.4"}]}"#,
        )
        .unwrap();
        let healed = VpsStore::load(&dir);
        let view = healed.view();
        assert_eq!(view.profiles.len(), 1);
        assert_eq!(view.profiles[0].mode, VpsMode::Ssh);
        assert_eq!(view.profiles[0].port, 22);
        assert_eq!(view.selected.as_deref(), Some("a"));
    }

    #[test]
    fn legacy_plain_secret_is_resealed_on_load() {
        let dir = temp_dir("plain-migrate");
        let legacy = format!("plain:{}", crate::secrets::b64_encode(b"rahasia"));
        let state = VpsState {
            profiles: vec![VpsProfile {
                id: "lama".into(),
                name: "Lama".into(),
                host: "1.2.3.4".into(),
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

    #[test]
    fn vless_and_vmess_profiles_extract_host_port_name_and_seal_link() {
        let dir = temp_dir("xray-profiles");
        let mut store = VpsStore::load(&dir);

        let vless_link = "vless://11111111-2222-3333-4444-555555555555@sg-node.example.com:8443?type=ws&security=tls&path=%2Fws#SG%20Fast";
        let mut input = VpsInput {
            mode: VpsMode::Vless,
            ..VpsInput::default()
        };
        let state = store.save_profile(&input, Some(vless_link)).unwrap();
        let p = &state.profiles[0];
        assert_eq!(p.mode, VpsMode::Vless);
        assert_eq!(p.name, "SG Fast");
        assert_eq!(p.host, "sg-node.example.com");
        assert_eq!(p.port, 8443);
        assert!(p.has_secret);

        let raw_file = fs::read_to_string(dir.join("vps.json")).unwrap();
        assert!(!raw_file.contains("11111111-2222"), "UUID must never be plain in vps.json");

        // Renaming and setting country without re-entering the link keeps the sealed link.
        input.id = Some(p.id.clone());
        input.name = "SG Utama".into();
        input.negara = "sg".into();
        let updated = store.save_profile(&input, None).unwrap();
        assert_eq!(updated.profiles[0].name, "SG Utama");
        assert_eq!(updated.profiles[0].negara, "SG");
        assert_eq!(store.secret(&p.id).as_deref(), Some(vless_link));
    }
}
