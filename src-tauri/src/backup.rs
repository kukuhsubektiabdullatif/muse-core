//! Backup & restore terenkripsi (`.musecorebackup`).
//!
//! Satu file berisi semua data aplikasi (akun, pool proxy + password, profil
//! VPS + secret/link, private key SSH, `known_hosts`, pengaturan) yang
//! dienkripsi password memakai PBKDF2-SHA256 + AES-256-GCM lewat Windows CNG
//! (tanpa crate tambahan). Sebelum restore, data yang ada disalin ke folder
//! `backup-undo/` supaya bisa dibatalkan dengan satu klik.

use crate::accounts::AccountStore;
use crate::proxies::ProxyStore;
use crate::secrets::{b64_decode, b64_encode, seal, unseal};
use crate::settings::{AppSettings, SettingsStore};
use crate::vps::VpsStore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "musecorebackup";
pub const MIN_PASSWORD_LEN: usize = 8;
const MAGIC: &[u8] = b"MUSECORE-BACKUP\n";
const DEFAULT_ITERATIONS: u32 = 600_000;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
pub const MAX_BACKUP_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_KEY_BYTES: u64 = 1024 * 1024;
const UNDO_DIR: &str = "backup-undo";
const UNDO_MANIFEST: &str = "undo.json";
/// Data files copied into the backup/undo snapshot.
const DATA_FILES: [&str; 7] = [
    "accounts.json",
    "pool.json",
    "vps.json",
    "settings.json",
    "known_hosts",
    "quota-groups.json",
    "vpns-imported.json",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Header {
    format: String,
    version: u32,
    kdf: String,
    iterations: u32,
    salt: String,
    cipher: String,
    nonce: String,
    created_at: String,
}

impl Default for Header {
    fn default() -> Self {
        Self {
            format: "musecore-backup".into(),
            version: 1,
            kdf: "PBKDF2-SHA256".into(),
            iterations: DEFAULT_ITERATIONS,
            salt: String::new(),
            cipher: "AES-256-GCM".into(),
            nonce: String::new(),
            created_at: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupKey {
    /// Original `key_path` of the VPS profile.
    pub original_path: String,
    pub file_name: String,
    pub content_b64: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupPayload {
    pub app_version: String,
    pub created_at: String,
    /// Accounts as stored (no secrets inside).
    pub accounts: Vec<serde_json::Value>,
    /// Pool entries with `passEnc` replaced by plain `pass`.
    pub proxies: Vec<serde_json::Value>,
    /// VPS state with `secretEnc` replaced by plain `secret`.
    pub vps: serde_json::Value,
    pub settings: AppSettings,
    pub known_hosts: Option<String>,
    pub keys: Vec<BackupKey>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct UndoKey {
    original_path: String,
    /// File name inside `backup-undo/keys`; empty = the file did not exist.
    saved_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct UndoManifest {
    created_at: String,
    files: Vec<String>,
    keys: Vec<UndoKey>,
}

/// Ringkasan isi backup/restore untuk ditampilkan di UI.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummary {
    pub accounts: usize,
    pub proxies: usize,
    pub profiles: usize,
    pub keys: usize,
}

fn now_iso() -> String {
    crate::proxies::now_iso()
}

fn today() -> String {
    now_iso().chars().take(10).collect()
}

/// Default file name shown in the save dialog.
pub fn default_file_name() -> String {
    format!("musecore-backup-{}.{EXTENSION}", today())
}

// ---------------------------------------------------------------------------
// Payload build / apply
// ---------------------------------------------------------------------------

/// Builds the backup payload from the live stores. Secrets are unsealed so the
/// backup can be restored on another machine/user; the whole payload is then
/// encrypted with the backup password.
pub fn build_payload(
    data_dir: &Path,
    accounts: &AccountStore,
    pool: &ProxyStore,
    vps: &VpsStore,
    settings: &SettingsStore,
    app_version: &str,
) -> Result<BackupPayload, String> {
    let account_list: Vec<_> = accounts.list().into_iter().cloned().collect();
    let accounts_json = serde_json::to_value(&account_list).map_err(|e| e.to_string())?;

    let mut proxies = serde_json::to_value(pool.all_entries()).map_err(|e| e.to_string())?;
    if let Some(list) = proxies.as_array_mut() {
        for item in list.iter_mut() {
            let Some(obj) = item.as_object_mut() else { continue };
            let plain = obj
                .remove("passEnc")
                .and_then(|v| v.as_str().map(str::to_string))
                .and_then(|stored| unseal(&stored))
                .unwrap_or_default();
            obj.insert("pass".into(), serde_json::Value::String(plain));
        }
    }

    let mut vps_json = serde_json::to_value(vps.raw()).map_err(|e| e.to_string())?;
    let mut keys: Vec<BackupKey> = Vec::new();
    if let Some(profiles) = vps_json.get_mut("profiles").and_then(|v| v.as_array_mut()) {
        for item in profiles.iter_mut() {
            let Some(obj) = item.as_object_mut() else { continue };
            let plain = obj
                .remove("secretEnc")
                .and_then(|v| v.as_str().map(str::to_string))
                .and_then(|stored| unseal(&stored))
                .unwrap_or_default();
            obj.insert("secret".into(), serde_json::Value::String(plain));
            let key_path = obj
                .get("keyPath")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if key_path.is_empty() {
                continue;
            }
            let path = Path::new(&key_path);
            let Ok(meta) = fs::metadata(path) else { continue };
            if !meta.is_file() || meta.len() > MAX_KEY_BYTES {
                continue;
            }
            let Ok(bytes) = fs::read(path) else { continue };
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "id_key".into());
            keys.push(BackupKey {
                original_path: key_path,
                file_name,
                content_b64: b64_encode(&bytes),
            });
        }
    }

    let known_hosts = fs::read_to_string(data_dir.join("known_hosts")).ok();

    Ok(BackupPayload {
        app_version: app_version.to_string(),
        created_at: now_iso(),
        accounts: accounts_json.as_array().cloned().unwrap_or_default(),
        proxies: proxies.as_array().cloned().unwrap_or_default(),
        vps: vps_json,
        settings: settings.get(),
        known_hosts,
        keys,
    })
}

pub fn summary_of(payload: &BackupPayload) -> BackupSummary {
    BackupSummary {
        accounts: payload.accounts.len(),
        proxies: payload.proxies.len(),
        profiles: payload
            .vps
            .get("profiles")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0),
        keys: payload.keys.len(),
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("gagal membuat folder: {e}"))?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| format!("gagal menulis file: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("gagal menulis file: {e}"))
}

/// A backup file is untrusted input: `file_name` must be one plain file name
/// (no separators, no `..`, no drive/colon) before it is joined to `keys/`.
fn safe_key_file_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains("..")
        || trimmed.chars().any(|c| c.is_control())
    {
        return None;
    }
    Some(trimmed.to_string())
}

/// The undo manifest is written by the app itself (never by a backup file);
/// its key paths may point outside the data dir (a user-picked `~/.ssh` key),
/// but they must still be clean absolute paths without `..` segments.
fn is_clean_absolute_path(path: &Path) -> bool {
    path.is_absolute()
        && !path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
}

/// Writes the payload back into the data dir (files re-sealed with DPAPI),
/// restoring SSH private key files too. The caller reloads the stores after.
///
/// The whole payload is validated before anything is written, and SSH key
/// files are only ever written inside `<data_dir>/keys/` (never to a path
/// supplied by the backup file).
pub fn write_payload(data_dir: &Path, payload: &BackupPayload) -> Result<BackupSummary, String> {
    // Validate the stores first so a corrupt/tampered backup cannot leave
    // half-overwritten live files behind.
    let restored_accounts = serde_json::from_value::<Vec<crate::accounts::Account>>(
        serde_json::Value::Array(payload.accounts.clone()),
    )
    .map_err(|e| format!("Data akun di backup tidak valid: {e}"))?;
    // Fork security patch: semantic validation of restored accounts. A backup
    // from someone else must not plant session folders outside `sessions/`,
    // arbitrary start URLs for the hidden monitor, or duplicate sessions.
    {
        let mut seen_ids = std::collections::HashSet::new();
        let mut seen_partitions = std::collections::HashSet::new();
        for account in &restored_accounts {
            if account.id.trim().is_empty() || !seen_ids.insert(account.id.clone()) {
                return Err("Backup ditolak: id akun kosong atau duplikat".into());
            }
            let partition = account.partition.trim();
            // Empty partition = account never opened; the app assigns one
            // later. Only unsafe or duplicated non-empty values are refused.
            if !partition.is_empty()
                && (partition.contains('/')
                    || partition.contains('\\')
                    || partition.contains("..")
                    || !seen_partitions.insert(partition.to_string()))
            {
                return Err("Backup ditolak: folder sesi akun tidak aman atau duplikat".into());
            }
            let url = account.last_url.trim();
            if !url.is_empty()
                && !(url.starts_with("https://muse.ai")
                    || url.starts_with("https://www.muse.ai")
                    || url.starts_with("https://meta.ai")
                    || url.starts_with("https://www.meta.ai"))
            {
                return Err("Backup ditolak: URL terakhir akun di luar muse.ai/meta.ai".into());
            }
        }
    }
    serde_json::from_value::<Vec<crate::proxies::ProxyEntry>>(serde_json::Value::Array(
        payload.proxies.clone(),
    ))
    .map_err(|e| format!("Data proxy di backup tidak valid: {e}"))?;
    // `vps: null` is the default for an old/empty backup: treat it as empty.
    if !payload.vps.is_null() {
        serde_json::from_value::<crate::vps::VpsState>(payload.vps.clone())
            .map_err(|e| format!("Data VPS di backup tidak valid: {e}"))?;
    }

    // Accounts: stored as the same JSON array shape as accounts.json.
    let accounts_text =
        serde_json::to_string_pretty(&payload.accounts).map_err(|e| e.to_string())?;

    // Proxies: `pass` -> sealed `passEnc`.
    let mut proxies = payload.proxies.clone();
    for item in proxies.iter_mut() {
        let Some(obj) = item.as_object_mut() else { continue };
        let plain = obj
            .remove("pass")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        obj.remove("passEnc");
        if let Some(sealed) = seal(&plain) {
            obj.insert("passEnc".into(), serde_json::Value::String(sealed));
        }
    }
    let pool_text = serde_json::to_string_pretty(&proxies).map_err(|e| e.to_string())?;

    // VPS: `secret` -> sealed `secretEnc`; key files always go into
    // `<data_dir>/keys/<safe name>` (a backup file cannot pick the target).
    let mut vps = payload.vps.clone();
    // Fork security patch: restored VPS state never auto-connects, and
    // profiles are revalidated (SSH username charset, xray modes disabled).
    if let Some(obj) = vps.as_object_mut() {
        obj.insert("autoConnect".into(), serde_json::Value::Bool(false));
    }
    if let Some(profiles) = vps.get("profiles").and_then(|v| v.as_array()) {
        for item in profiles {
            let mode = item.get("mode").and_then(|v| v.as_str()).unwrap_or("");
            if mode == "vless" || mode == "vmess" {
                return Err("Backup ditolak: profil VLESS/VMess dinonaktifkan di fork ini".into());
            }
            let user = item.get("user").and_then(|v| v.as_str()).unwrap_or("");
            if !user.is_empty()
                && (user.starts_with('-')
                    || !user.chars().all(|c| {
                        c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')
                    }))
            {
                return Err("Backup ditolak: username SSH profil tidak aman".into());
            }
        }
    }
    let keys_dir = data_dir.join("keys");
    let mut restored_keys: Vec<(String, String)> = Vec::new();
    for (index, key) in payload.keys.iter().enumerate() {
        let Some(bytes) = b64_decode(&key.content_b64) else { continue };
        let safe_name = safe_key_file_name(&key.file_name)
            .unwrap_or_else(|| format!("id_key_{}", index + 1));
        let destination = keys_dir.join(&safe_name);
        if atomic_write(&destination, &bytes).is_err() {
            continue;
        }
        restored_keys.push((
            key.original_path.clone(),
            destination.to_string_lossy().to_string(),
        ));
    }
    if let Some(profiles) = vps.get_mut("profiles").and_then(|v| v.as_array_mut()) {
        for item in profiles.iter_mut() {
            let Some(obj) = item.as_object_mut() else { continue };
            let plain = obj
                .remove("secret")
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default();
            obj.remove("secretEnc");
            if let Some(sealed) = seal(&plain) {
                obj.insert("secretEnc".into(), serde_json::Value::String(sealed));
            }
            if let Some(key_path) = obj.get("keyPath").and_then(|v| v.as_str()).map(str::to_string) {
                if let Some((_, dest)) = restored_keys.iter().find(|(orig, _)| *orig == key_path) {
                    obj.insert("keyPath".into(), serde_json::Value::String(dest.clone()));
                }
            }
        }
    }
    let vps_text = serde_json::to_string_pretty(&vps).map_err(|e| e.to_string())?;

    let settings_text =
        serde_json::to_string_pretty(&payload.settings).map_err(|e| e.to_string())?;

    atomic_write(&data_dir.join("accounts.json"), accounts_text.as_bytes())?;
    atomic_write(&data_dir.join("pool.json"), pool_text.as_bytes())?;
    atomic_write(&data_dir.join("vps.json"), vps_text.as_bytes())?;
    atomic_write(&data_dir.join("settings.json"), settings_text.as_bytes())?;

    let known_hosts = data_dir.join("known_hosts");
    match &payload.known_hosts {
        Some(text) => atomic_write(&known_hosts, text.as_bytes())?,
        None => {
            let _ = fs::remove_file(&known_hosts);
        }
    }

    Ok(summary_of(payload))
}

// ---------------------------------------------------------------------------
// Undo snapshot
// ---------------------------------------------------------------------------

fn undo_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(UNDO_DIR)
}

/// True when a previous restore left an undo snapshot behind.
pub fn undo_available(data_dir: &Path) -> bool {
    undo_dir(data_dir).join(UNDO_MANIFEST).is_file()
}

/// Copies the current data files (+ referenced SSH key files) into
/// `backup-undo/` before a restore overwrites them.
pub fn snapshot_undo(data_dir: &Path) -> Result<(), String> {
    let dir = undo_dir(data_dir);
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
    fs::create_dir_all(dir.join("keys")).map_err(|e| format!("gagal membuat folder undo: {e}"))?;
    let mut manifest = UndoManifest { created_at: now_iso(), ..Default::default() };
    for name in DATA_FILES {
        let src = data_dir.join(name);
        if src.is_file() {
            fs::copy(&src, dir.join(name)).map_err(|e| format!("gagal menyalin {name}: {e}"))?;
            manifest.files.push(name.to_string());
        }
    }
    // Key files referenced by the current vps.json.
    if let Ok(text) = fs::read_to_string(data_dir.join("vps.json")) {
        if let Ok(state) = serde_json::from_str::<crate::vps::VpsState>(&text) {
            let mut index = 0usize;
            for profile in &state.profiles {
                let key_path = profile.key_path.trim();
                if key_path.is_empty() {
                    continue;
                }
                let src = Path::new(key_path);
                if !src.is_file() {
                    continue;
                }
                index += 1;
                let file_name = src
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "id_key".into());
                let saved_name = format!("{index}-{file_name}");
                if fs::copy(src, dir.join("keys").join(&saved_name)).is_ok() {
                    manifest.keys.push(UndoKey {
                        original_path: key_path.to_string(),
                        saved_name,
                    });
                }
            }
        }
    }
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    atomic_write(&dir.join(UNDO_MANIFEST), text.as_bytes())?;
    Ok(())
}

/// Restores the undo snapshot written by the last restore and drops it.
pub fn apply_undo(data_dir: &Path) -> Result<(), String> {
    let dir = undo_dir(data_dir);
    let text = fs::read_to_string(dir.join(UNDO_MANIFEST))
        .map_err(|_| "Tidak ada restore terakhir yang bisa dibatalkan.".to_string())?;
    let manifest: UndoManifest =
        serde_json::from_str(&text).map_err(|_| "Data undo rusak.".to_string())?;
    for name in DATA_FILES {
        let src = dir.join(name);
        if manifest.files.iter().any(|f| f == name) && src.is_file() {
            let bytes = fs::read(&src).map_err(|e| format!("gagal membaca undo {name}: {e}"))?;
            atomic_write(&data_dir.join(name), &bytes)?;
        } else if !manifest.files.iter().any(|f| f == name) {
            // File did not exist before the restore; drop the restored copy.
            let _ = fs::remove_file(data_dir.join(name));
        }
    }
    for key in &manifest.keys {
        // Both names come from the undo manifest: keep the source inside the
        // undo folder and never write outside the app data dir.
        let Some(saved_name) = safe_key_file_name(&key.saved_name) else {
            continue;
        };
        let src = dir.join("keys").join(&saved_name);
        let original = Path::new(&key.original_path);
        if src.is_file() && is_clean_absolute_path(original) {
            let bytes = fs::read(&src).map_err(|e| format!("gagal membaca undo key: {e}"))?;
            let _ = atomic_write(original, &bytes);
        }
    }
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

// ---------------------------------------------------------------------------
// Encryption (PBKDF2-SHA256 + AES-256-GCM via Windows CNG)
// ---------------------------------------------------------------------------

/// Encrypts the payload into the `.musecorebackup` file bytes.
pub fn encrypt_backup(password: &str, payload: &BackupPayload) -> Result<Vec<u8>, String> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(format!("Password minimal {MIN_PASSWORD_LEN} karakter."));
    }
    let plaintext = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    random_bytes(&mut salt)?;
    random_bytes(&mut nonce)?;
    let mut header = Header {
        salt: b64_encode(&salt),
        nonce: b64_encode(&nonce),
        created_at: now_iso(),
        ..Default::default()
    };
    header.iterations = DEFAULT_ITERATIONS;
    let header_bytes = serde_json::to_vec(&header).map_err(|e| e.to_string())?;
    let ciphertext = aead_encrypt(password, &salt, &nonce, &header_bytes, &plaintext)?;
    let mut out = Vec::with_capacity(MAGIC.len() + 4 + header_bytes.len() + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Info from the unencrypted header, read before asking for the password.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileInfo {
    pub version: u32,
    pub created_at: String,
}

/// Validates the header of a backup file without decrypting the payload, so
/// the UI can reject a wrong file before asking for a password.
pub fn inspect_file(bytes: &[u8]) -> Result<BackupFileInfo, String> {
    let bad = || "File backup rusak atau tidak lengkap.".to_string();
    if bytes.len() < MAGIC.len() + 4 || !bytes.starts_with(MAGIC) {
        return Err("File ini bukan backup Musecore.".into());
    }
    let mut pos = MAGIC.len();
    let len = u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
    pos += 4;
    if len == 0 || pos + len > bytes.len() {
        return Err(bad());
    }
    let header_bytes = &bytes[pos..pos + len];
    let header: Header = serde_json::from_slice(header_bytes).map_err(|_| bad())?;
    if header.format != "musecore-backup" || header.version != 1 || header.kdf != "PBKDF2-SHA256" {
        return Err("Versi backup tidak didukung.".into());
    }
    if header.iterations == 0 || header.iterations > 10_000_000 {
        return Err(bad());
    }
    let salt = b64_decode(&header.salt).ok_or_else(bad)?;
    let nonce = b64_decode(&header.nonce).ok_or_else(bad)?;
    if salt.len() != SALT_LEN || nonce.len() != NONCE_LEN {
        return Err(bad());
    }
    // Ciphertext must at least hold the 16-byte GCM tag.
    if bytes.len() - (pos + len) < 16 {
        return Err(bad());
    }
    Ok(BackupFileInfo { version: header.version, created_at: header.created_at })
}

/// Decrypts `.musecorebackup` bytes. A wrong password or a tampered file is
/// reported as one clear error.
pub fn decrypt_backup(password: &str, bytes: &[u8]) -> Result<BackupPayload, String> {
    let bad = || "Password salah atau file backup rusak.".to_string();
    if bytes.len() < MAGIC.len() + 4 || !bytes.starts_with(MAGIC) {
        return Err("File ini bukan backup Musecore.".into());
    }
    let mut pos = MAGIC.len();
    let len = u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
    pos += 4;
    if len == 0 || pos + len > bytes.len() {
        return Err(bad());
    }
    let header_bytes = &bytes[pos..pos + len];
    let header: Header = serde_json::from_slice(header_bytes).map_err(|_| bad())?;
    if header.format != "musecore-backup" || header.version != 1 || header.kdf != "PBKDF2-SHA256" {
        return Err("Versi backup tidak didukung.".into());
    }
    if header.iterations == 0 || header.iterations > 10_000_000 {
        return Err(bad());
    }
    let salt = b64_decode(&header.salt).ok_or_else(bad)?;
    let nonce = b64_decode(&header.nonce).ok_or_else(bad)?;
    if salt.len() != SALT_LEN || nonce.len() != NONCE_LEN {
        return Err(bad());
    }
    let ciphertext = &bytes[pos + len..];
    let plaintext = aead_decrypt(
        password,
        &salt,
        &nonce,
        header_bytes,
        ciphertext,
        header.iterations,
    )
    .map_err(|_| bad())?;
    serde_json::from_slice(&plaintext).map_err(|_| bad())
}

fn random_bytes(out: &mut [u8]) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
        let status = unsafe { BCryptGenRandom(None, out, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
        if status.0 < 0 {
            return Err("gagal membuat angka acak".into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = out;
        Err("backup hanya didukung di Windows".into())
    }
}

#[cfg(windows)]
mod cng {
    use windows::Win32::Foundation::NTSTATUS;
    use windows::Win32::Security::Cryptography::{
        BCryptCloseAlgorithmProvider, BCryptDecrypt, BCryptDeriveKeyPBKDF2, BCryptDestroyKey,
        BCryptEncrypt, BCryptGenerateSymmetricKey, BCryptOpenAlgorithmProvider, BCryptSetProperty,
        BCRYPT_ALG_HANDLE, BCRYPT_ALG_HANDLE_HMAC_FLAG, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO,
        BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION, BCRYPT_CHAINING_MODE,
        BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCRYPT_SHA256_ALGORITHM,
    };

    struct Alg(BCRYPT_ALG_HANDLE);
    impl Drop for Alg {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = BCryptCloseAlgorithmProvider(self.0, 0);
                }
            }
        }
    }
    struct Key(BCRYPT_KEY_HANDLE);
    impl Drop for Key {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = BCryptDestroyKey(self.0);
                }
            }
        }
    }

    fn ok(status: NTSTATUS) -> Result<(), String> {
        if status.0 >= 0 {
            Ok(())
        } else {
            Err(format!("crypto error 0x{:08x}", status.0 as u32))
        }
    }

    pub fn pbkdf2_sha256(password: &str, salt: &[u8], iterations: u32, out: &mut [u8]) -> Result<(), String> {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        unsafe {
            ok(BCryptOpenAlgorithmProvider(
                &mut alg,
                BCRYPT_SHA256_ALGORITHM,
                None,
                BCRYPT_ALG_HANDLE_HMAC_FLAG,
            ))?;
        }
        let alg = Alg(alg);
        unsafe {
            ok(BCryptDeriveKeyPBKDF2(
                alg.0,
                Some(password.as_bytes()),
                Some(salt),
                iterations as u64,
                out,
                0,
            ))
        }
    }

    fn aes_key(key: &[u8]) -> Result<(Alg, Key), String> {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        unsafe {
            ok(BCryptOpenAlgorithmProvider(
                &mut alg,
                windows::Win32::Security::Cryptography::BCRYPT_AES_ALGORITHM,
                None,
                windows::Win32::Security::Cryptography::BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
            ))?;
        }
        let alg = Alg(alg);
        let mode_bytes: Vec<u8> = "ChainingModeGCM\0"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        unsafe {
            ok(BCryptSetProperty(alg.0.into(), BCRYPT_CHAINING_MODE, &mode_bytes, 0))?;
        }
        let mut hkey = BCRYPT_KEY_HANDLE::default();
        unsafe {
            ok(BCryptGenerateSymmetricKey(alg.0, &mut hkey, None, key, 0))?;
        }
        Ok((alg, Key(hkey)))
    }

    pub fn encrypt(key: &[u8], nonce: &[u8], aad: &[u8], plain: &[u8]) -> Result<Vec<u8>, String> {
        let (_alg, hkey) = aes_key(key)?;
        let mut tag = [0u8; 16];
        let mut out = vec![0u8; plain.len()];
        let mut info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: std::mem::size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_ptr() as *mut u8,
            cbNonce: nonce.len() as u32,
            pbAuthData: aad.as_ptr() as *mut u8,
            cbAuthData: aad.len() as u32,
            pbTag: tag.as_mut_ptr(),
            cbTag: tag.len() as u32,
            ..Default::default()
        };
        let mut written = 0u32;
        let input = if plain.is_empty() { None } else { Some(plain) };
        unsafe {
            ok(BCryptEncrypt(
                hkey.0,
                input,
                Some(&mut info as *mut _ as *const core::ffi::c_void),
                None,
                Some(&mut out),
                &mut written,
                BCRYPT_FLAGS(0),
            ))?;
        }
        out.truncate(written as usize);
        out.extend_from_slice(&tag);
        Ok(out)
    }

    pub fn decrypt(key: &[u8], nonce: &[u8], aad: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
        if data.len() < 16 {
            return Err("data terlalu pendek".into());
        }
        let (ct, tag) = data.split_at(data.len() - 16);
        let (_alg, hkey) = aes_key(key)?;
        let mut tag_arr = [0u8; 16];
        tag_arr.copy_from_slice(tag);
        let mut info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: std::mem::size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_ptr() as *mut u8,
            cbNonce: nonce.len() as u32,
            pbAuthData: aad.as_ptr() as *mut u8,
            cbAuthData: aad.len() as u32,
            pbTag: tag_arr.as_mut_ptr(),
            cbTag: tag_arr.len() as u32,
            ..Default::default()
        };
        let mut out = vec![0u8; ct.len()];
        let mut written = 0u32;
        let input = if ct.is_empty() { None } else { Some(ct) };
        unsafe {
            ok(BCryptDecrypt(
                hkey.0,
                input,
                Some(&mut info as *mut _ as *const core::ffi::c_void),
                None,
                Some(&mut out),
                &mut written,
                BCRYPT_FLAGS(0),
            ))?;
        }
        out.truncate(written as usize);
        Ok(out)
    }
}

#[cfg(windows)]
fn derive_key(password: &str, salt: &[u8], iterations: u32) -> Result<[u8; KEY_LEN], String> {
    let mut key = [0u8; KEY_LEN];
    cng::pbkdf2_sha256(password, salt, iterations, &mut key)?;
    Ok(key)
}

#[cfg(windows)]
fn aead_encrypt(
    password: &str,
    salt: &[u8],
    nonce: &[u8],
    aad: &[u8],
    plain: &[u8],
) -> Result<Vec<u8>, String> {
    let key = derive_key(password, salt, DEFAULT_ITERATIONS)?;
    cng::encrypt(&key, nonce, aad, plain)
}

#[cfg(windows)]
fn aead_decrypt(
    password: &str,
    salt: &[u8],
    nonce: &[u8],
    aad: &[u8],
    data: &[u8],
    iterations: u32,
) -> Result<Vec<u8>, String> {
    let key = derive_key(password, salt, iterations)?;
    cng::decrypt(&key, nonce, aad, data)
}

#[cfg(not(windows))]
fn aead_encrypt(_: &str, _: &[u8], _: &[u8], _: &[u8], _: &[u8]) -> Result<Vec<u8>, String> {
    Err("backup hanya didukung di Windows".into())
}

#[cfg(windows)]
fn aead_encrypt_iter(
    password: &str,
    salt: &[u8],
    nonce: &[u8],
    aad: &[u8],
    plain: &[u8],
    iterations: u32,
) -> Result<Vec<u8>, String> {
    let key = derive_key(password, salt, iterations)?;
    cng::encrypt(&key, nonce, aad, plain)
}

#[cfg(not(windows))]
fn aead_encrypt_iter(_: &str, _: &[u8], _: &[u8], _: &[u8], _: &[u8], _: u32) -> Result<Vec<u8>, String> {
    Err("backup hanya didukung di Windows".into())
}

#[cfg(not(windows))]
fn aead_decrypt(
    _: &str,
    _: &[u8],
    _: &[u8],
    _: &[u8],
    _: &[u8],
    _: u32,
) -> Result<Vec<u8>, String> {
    Err("backup hanya didukung di Windows".into())
}

// ---------------------------------------------------------------------------
// Cadangan seragam HP <-> PC (.mrbak, format MuseRoom Android)
// ---------------------------------------------------------------------------
//
// Envelope JSON sama persis Android: magic MUSEROOM-BACKUP, format 1,
// PBKDF2-HMAC-SHA256 210.000 iterasi, AES-256-GCM tanpa AAD, salt/iv/
// ciphertext base64. Isi: groups/proxies/vpns/accounts/settings skema
// Android (dibaca HP apa adanya) + field tambahan "desktop" berisi payload
// desktop utuh (diabaikan Android) supaya ekspor PC -> impor PC tidak
// kehilangan VPS/SSH/settings. Sesi login tidak ikut di kedua arah.

pub const MRBAK_EXTENSION: &str = "mrbak";
const MRBAK_MAGIC: &str = "MUSEROOM-BACKUP";
const MRBAK_ITERATIONS: u32 = 210_000;
pub const MAX_MRBAK_BYTES: u64 = 10_000_000;

pub fn mrbak_default_file_name() -> String {
    format!("museroom-cadangan-{}.{MRBAK_EXTENSION}", today())
}

fn str_field(v: &serde_json::Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

/// Bangun isi .mrbak dari data desktop sekarang.
pub fn build_mrbak_payload(
    data_dir: &Path,
    accounts: &AccountStore,
    pool: &ProxyStore,
    vps: &VpsStore,
    settings: &SettingsStore,
    app_version: &str,
) -> Result<serde_json::Value, String> {
    let desktop = build_payload(data_dir, accounts, pool, vps, settings, app_version)?;

    // Grup Webshare dari quota-groups.json (API key dibuka dari DPAPI).
    let groups_raw: Vec<serde_json::Value> = fs::read_to_string(data_dir.join("quota-groups.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut group_hosts: Vec<(String, Vec<String>)> = Vec::new();
    let mut groups = Vec::new();
    for g in &groups_raw {
        let sealed = str_field(g, "dpapiBlob");
        let api_key = if sealed.is_empty() {
            String::new()
        } else {
            unseal(&sealed).ok_or_else(|| {
                format!(
                    "API key proxy {} tidak terbaca dari kunci PC ini, cadangan dibatalkan supaya tidak ada rahasia yang hilang diam-diam.",
                    str_field(g, "name")
                )
            })?
        };
        let hosts: Vec<String> = g
            .get("hosts")
            .and_then(|h| h.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        group_hosts.push((str_field(g, "id"), hosts));
        groups.push(serde_json::json!({
            "id": str_field(g, "id"),
            "name": str_field(g, "name"),
            "apiKey": api_key,
            "usedBytes": g.get("usedBytes").and_then(|x| x.as_u64()).unwrap_or(0),
            "quotaBytes": g.get("quotaBytes").and_then(|x| x.as_u64()).unwrap_or(0),
            "projected": g.get("projected").and_then(|x| x.as_bool()).unwrap_or(false),
            "periodStart": str_field(g, "periodStart"),
            "periodEnd": str_field(g, "periodEnd"),
            "updatedAtUnix": g.get("updatedAtUnix").and_then(|x| x.as_u64()).unwrap_or(0),
            "officialOk": g.get("officialOk").and_then(|x| x.as_bool()).unwrap_or(false),
        }));
    }

    let proxies: Vec<serde_json::Value> = pool
        .all_entries()
        .iter()
        .map(|p| {
            let group_id = group_hosts
                .iter()
                .find(|(_, hosts)| hosts.iter().any(|h| h == &p.host))
                .map(|(id, _)| id.clone())
                .unwrap_or_default();
            let password = p
                .pass_enc
                .as_deref()
                .and_then(unseal)
                .unwrap_or_default();
            serde_json::json!({
                "id": p.id, "groupId": group_id, "host": p.host, "port": p.port,
                "username": p.user, "password": password, "stale": false,
            })
        })
        .collect();

    // Android maks 8 akun; akun ke-9 dst tetap utuh di field desktop.
    let accounts_json: Vec<serde_json::Value> = accounts
        .list()
        .into_iter()
        .take(8)
        .enumerate()
        .map(|(i, a)| {
            serde_json::json!({
                "id": a.id, "name": a.label, "slot": i + 1,
                "proxyId": a.proxy_id.clone().unwrap_or_default(),
                "noProxy": a.proxy_id.is_none() && a.vps_id.is_none(),
                "vpnId": "", "keepAwake": !a.asleep,
                "localeMode": if a.locale.is_empty() { "auto" } else { "manual" },
                "localePreset": a.locale,
                "avatarManual": false, "avatarPngB64": "",
            })
        })
        .collect();

    let theme = serde_json::to_value(settings.get().theme)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "dark".into());
    Ok(serde_json::json!({
        "format": 1,
        "createdAt": now_iso().chars().take(16).collect::<String>().replace('T', " "),
        "settings": { "theme": theme, "doneNotif": settings.get().notifications_enabled },
        "groups": groups,
        "proxies": proxies,
        "vpns": [],
        "accounts": accounts_json,
        "desktop": serde_json::to_value(&desktop).map_err(|e| e.to_string())?,
    }))
}

pub fn mrbak_summary(payload: &serde_json::Value) -> BackupSummary {
    let len = |k: &str| payload.get(k).and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
    BackupSummary {
        accounts: len("accounts"),
        proxies: len("proxies"),
        profiles: len("groups") + len("vpns"),
        keys: 0,
    }
}

pub fn encrypt_mrbak(password: &str, payload: &serde_json::Value) -> Result<Vec<u8>, String> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(format!("Password minimal {MIN_PASSWORD_LEN} karakter."));
    }
    let plaintext = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    random_bytes(&mut salt)?;
    random_bytes(&mut nonce)?;
    let ciphertext = aead_encrypt_iter(password, &salt, &nonce, &[], &plaintext, MRBAK_ITERATIONS)?;
    let envelope = serde_json::json!({
        "magic": MRBAK_MAGIC,
        "format": 1,
        "kdf": "PBKDF2-HMAC-SHA256",
        "iterations": MRBAK_ITERATIONS,
        "salt": b64_encode(&salt),
        "iv": b64_encode(&nonce),
        "ciphertext": b64_encode(&ciphertext),
    });
    serde_json::to_vec(&envelope).map_err(|e| e.to_string())
}

/// Cek envelope .mrbak tanpa password (sebelum UI minta password).
pub fn inspect_mrbak(bytes: &[u8]) -> Result<BackupFileInfo, String> {
    let envelope: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| "Berkas ini bukan cadangan MuseRoom (.mrbak).".to_string())?;
    if envelope.get("magic").and_then(|v| v.as_str()) != Some(MRBAK_MAGIC) {
        return Err("Berkas ini bukan cadangan MuseRoom (.mrbak).".into());
    }
    let format = envelope.get("format").and_then(|v| v.as_u64()).unwrap_or(0);
    if format != 1 {
        return Err(format!(
            "Format cadangan versi {format} belum dikenal aplikasi ini. Perbarui MuseRoom dulu, lalu impor lagi."
        ));
    }
    let iterations = envelope.get("iterations").and_then(|v| v.as_u64()).unwrap_or(0);
    if !(50_000..=2_000_000).contains(&iterations) {
        return Err("Berkas cadangan rusak (parameter enkripsi tidak wajar).".into());
    }
    Ok(BackupFileInfo { version: 1, created_at: String::new() })
}

pub fn decrypt_mrbak(password: &str, bytes: &[u8]) -> Result<serde_json::Value, String> {
    inspect_mrbak(bytes)?;
    let bad = || "Cadangan tidak bisa dibuka. Kata sandi salah atau berkas rusak; data di PC ini tidak berubah.".to_string();
    let envelope: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| bad())?;
    let iterations = envelope.get("iterations").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    let salt = b64_decode(&str_field(&envelope, "salt")).ok_or_else(bad)?;
    let iv = b64_decode(&str_field(&envelope, "iv")).ok_or_else(bad)?;
    let body = b64_decode(&str_field(&envelope, "ciphertext")).ok_or_else(bad)?;
    if salt.is_empty() || iv.len() != NONCE_LEN || body.len() < 16 {
        return Err(bad());
    }
    let plain = aead_decrypt(password, &salt, &iv, &[], &body, iterations).map_err(|_| bad())?;
    let payload: serde_json::Value = serde_json::from_slice(&plain).map_err(|_| bad())?;
    // Validasi isi sebelum menyentuh data lama (berkas = input tak tepercaya).
    for key in ["groups", "proxies", "vpns", "accounts"] {
        let arr = payload.get(key).and_then(|v| v.as_array()).cloned().unwrap_or_default();
        if arr.len() > 512 {
            return Err("Isi cadangan tidak wajar, impor dibatalkan. Data lama aman.".into());
        }
        for item in &arr {
            if str_field(item, "id").trim().is_empty() {
                return Err("Isi cadangan tidak lengkap, impor dibatalkan. Data lama aman.".into());
            }
        }
    }
    for p in payload.get("proxies").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let port = p.get("port").and_then(|v| v.as_u64()).unwrap_or(0);
        if str_field(&p, "host").trim().is_empty() || port == 0 || port > 65535 {
            return Err("Isi cadangan tidak lengkap, impor dibatalkan. Data lama aman.".into());
        }
    }
    Ok(payload)
}

fn read_json_array(path: &Path) -> Vec<serde_json::Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn unique_id(wanted: &str, taken: &[serde_json::Value], prefix: &str) -> String {
    let clash = taken.iter().any(|v| str_field(v, "id") == wanted);
    if !wanted.trim().is_empty() && !clash {
        return wanted.to_string();
    }
    for n in 1..100_000 {
        let cand = format!("{prefix}-impor-{n}");
        if !taken.iter().any(|v| str_field(v, "id") == cand) {
            return cand;
        }
    }
    format!("{prefix}-impor-x")
}

/// Terapkan .mrbak. `replace` = ganti semua (payload desktop utuh dipakai
/// bila ada), selain itu gabung: nama akun sama dilewati, grup/proxy sama
/// tidak diduplikat. Profil VPN WireGuard dari HP disimpan tersegel di
/// `vpns-imported.json` (desktop belum punya runner WireGuard; tidak
/// dibuang diam-diam, bisa diekspor balik). Pemanggil wajib snapshot undo
/// + berhentiin view dulu, sama seperti restore biasa.
pub fn apply_mrbak(
    data_dir: &Path,
    payload: &serde_json::Value,
    replace: bool,
) -> Result<BackupSummary, String> {
    if replace {
        if let Some(desktop) = payload.get("desktop") {
            let full: BackupPayload = serde_json::from_value(desktop.clone())
                .map_err(|e| format!("Data desktop di cadangan tidak valid: {e}"))?;
            let summary = write_payload(data_dir, &full)?;
            write_mrbak_groups(data_dir, payload, true)?;
            write_imported_vpns(data_dir, payload)?;
            return Ok(summary);
        }
    }

    let mut accounts = if replace { Vec::new() } else { read_json_array(&data_dir.join("accounts.json")) };
    let mut pool = if replace { Vec::new() } else { read_json_array(&data_dir.join("pool.json")) };

    // Grup dulu supaya proxy bisa dipetakan; dedupe hash API key.
    let group_map = write_mrbak_groups(data_dir, payload, replace)?;

    // Proxy: sama bila host/port/username sama.
    let mut proxy_map: std::collections::HashMap<String, String> = Default::default();
    let mut proxies_added = 0usize;
    for p in payload.get("proxies").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let existing = pool.iter().find(|e| {
            str_field(e, "host") == str_field(&p, "host")
                && e.get("port").and_then(|x| x.as_u64()) == p.get("port").and_then(|x| x.as_u64())
                && str_field(e, "user") == str_field(&p, "username")
        });
        if let Some(e) = existing {
            proxy_map.insert(str_field(&p, "id"), str_field(e, "id"));
            continue;
        }
        let new_id = unique_id(&str_field(&p, "id"), &pool, "proxy");
        let mut entry = serde_json::json!({
            "id": new_id, "host": str_field(&p, "host"),
            "port": p.get("port").and_then(|x| x.as_u64()).unwrap_or(0),
            "skema": "http", "user": str_field(&p, "username"),
            "negara": "", "negaraOtomatis": false, "status": "bebas",
            "dipakaiOleh": [], "dipakai": null, "probeTerakhir": null,
            "gagalBerturut": 0, "gagalTerakhir": null, "gagalCause": null,
            "negaraBelumTerverifikasi": false, "lockAt": null,
            "groupId": group_map.get(&str_field(&p, "groupId")).cloned(),
        });
        if let Some(sealed) = seal(&str_field(&p, "password")) {
            if let Some(obj) = entry.as_object_mut() {
                obj.insert("passEnc".into(), serde_json::Value::String(sealed));
            }
        }
        // Skema/status desktop divalidasi serde saat store dimuat ulang;
        // entri tak valid ditolak di sini, bukan diam-diam merusak pool.
        serde_json::from_value::<crate::proxies::ProxyEntry>(entry.clone())
            .map_err(|e| format!("Data proxy di cadangan tidak valid: {e}"))?;
        proxy_map.insert(str_field(&p, "id"), new_id);
        pool.push(entry);
        proxies_added += 1;
    }

    // Akun: nama sama dilewati saat gabung.
    let mut accounts_added = 0usize;
    for a in payload.get("accounts").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let name = str_field(&a, "name");
        if name.trim().is_empty() {
            continue;
        }
        if !replace
            && accounts.iter().any(|e| str_field(e, "label").eq_ignore_ascii_case(&name))
        {
            continue;
        }
        let new_id = unique_id(&str_field(&a, "id"), &accounts, "akun");
        let proxy_id = proxy_map.get(&str_field(&a, "proxyId")).cloned();
        let mut account = serde_json::to_value(crate::accounts::Account {
            id: new_id.clone(),
            label: name,
            proxy_id,
            asleep: !a.get("keepAwake").and_then(|x| x.as_bool()).unwrap_or(false),
            locale: if str_field(&a, "localeMode") == "manual" {
                str_field(&a, "localePreset")
            } else {
                String::new()
            },
            ..Default::default()
        })
        .map_err(|e| e.to_string())?;
        if let Some(obj) = account.as_object_mut() {
            obj.insert("partition".into(), serde_json::Value::String(String::new()));
            obj.insert("lastUrl".into(), serde_json::Value::String("https://muse.ai".into()));
        }
        accounts.push(account);
        accounts_added += 1;
    }

    let accounts_text = serde_json::to_string_pretty(&accounts).map_err(|e| e.to_string())?;
    let pool_text = serde_json::to_string_pretty(&pool).map_err(|e| e.to_string())?;
    atomic_write(&data_dir.join("accounts.json"), accounts_text.as_bytes())?;
    atomic_write(&data_dir.join("pool.json"), pool_text.as_bytes())?;
    write_imported_vpns(data_dir, payload)?;
    let _ = proxies_added;
    Ok(BackupSummary {
        accounts: accounts_added,
        proxies: proxies_added,
        profiles: payload.get("vpns").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0),
        keys: 0,
    })
}

/// Tulis grup .mrbak ke quota-groups.json (API key disegel ulang DPAPI),
/// kembalikan peta id lama -> id tersimpan.
fn write_mrbak_groups(
    data_dir: &Path,
    payload: &serde_json::Value,
    replace: bool,
) -> Result<std::collections::HashMap<String, String>, String> {
    let path = data_dir.join("quota-groups.json");
    let mut stored = if replace { Vec::new() } else { read_json_array(&path) };
    let mut map: std::collections::HashMap<String, String> = Default::default();
    for g in payload.get("groups").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let api_key = str_field(&g, "apiKey");
        let hash = if api_key.is_empty() {
            String::new()
        } else {
            crate::quota_groups::sha256_hex(api_key.as_bytes())
        };
        let existing = stored.iter().find(|e| {
            !hash.is_empty() && str_field(e, "apiKeyHash") == hash
        });
        if let Some(e) = existing {
            map.insert(str_field(&g, "id"), str_field(e, "id"));
            continue;
        }
        let new_id = unique_id(&str_field(&g, "id"), &stored, "grup");
        let hosts: Vec<String> = payload
            .get("proxies")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter(|p| str_field(p, "groupId") == str_field(&g, "id"))
                    .map(|p| str_field(p, "host"))
                    .collect()
            })
            .unwrap_or_default();
        stored.push(serde_json::json!({
            "id": new_id, "name": str_field(&g, "name"),
            "dpapiBlob": if api_key.is_empty() { String::new() } else { seal(&api_key).unwrap_or_default() },
            "apiKeyHash": hash,
            "needsKey": api_key.is_empty(),
            "failCount": 0, "nextRetryUnix": 0, "hosts": hosts,
            "usedBytes": g.get("usedBytes").and_then(|x| x.as_u64()).unwrap_or(0),
            "quotaBytes": g.get("quotaBytes").and_then(|x| x.as_u64()).unwrap_or(0),
            "projected": g.get("projected").and_then(|x| x.as_bool()).unwrap_or(false),
            "periodStart": str_field(&g, "periodStart"),
            "periodEnd": str_field(&g, "periodEnd"),
            "updatedAtUnix": g.get("updatedAtUnix").and_then(|x| x.as_u64()).unwrap_or(0),
            "lastError": "",
            "officialOk": g.get("officialOk").and_then(|x| x.as_bool()).unwrap_or(false),
        }));
        map.insert(str_field(&g, "id"), new_id);
    }
    let text = serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())?;
    atomic_write(&path, text.as_bytes())?;
    Ok(map)
}

fn write_imported_vpns(data_dir: &Path, payload: &serde_json::Value) -> Result<(), String> {
    let vpns = payload.get("vpns").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if vpns.is_empty() {
        return Ok(());
    }
    let sealed: Vec<serde_json::Value> = vpns
        .iter()
        .map(|v| {
            serde_json::json!({
                "id": str_field(v, "id"), "name": str_field(v, "name"),
                "sealedConf": seal(&str_field(v, "conf")).unwrap_or_default(),
                "endpoint": str_field(v, "endpoint"),
            })
        })
        .collect();
    let text = serde_json::to_string_pretty(&sealed).map_err(|e| e.to_string())?;
    atomic_write(&data_dir.join("vpns-imported.json"), text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("musecore-backup-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_payload() -> BackupPayload {
        BackupPayload {
            app_version: "0.3.1".into(),
            created_at: "2026-12-25T00:00:00Z".into(),
            accounts: vec![serde_json::json!({"id":"a1","label":"Bejo","email":"bejo@example.com","siap":true})],
            proxies: vec![serde_json::json!({"id":"p1","host":"1.2.3.4","port":8080,"skema":"socks5","user":"u","pass":"rahasia"})],
            vps: serde_json::json!({"profiles":[{"id":"v1","name":"sg","mode":"ssh","host":"1.2.3.4","port":22,"user":"root","secret":"pw"}],"selected":"v1","required":false,"autoConnect":false}),
            settings: AppSettings::default(),
            known_hosts: Some("host ssh-ed25519 AAAA\n".into()),
            keys: vec![BackupKey {
                original_path: "".into(),
                file_name: "id_ed25519".into(),
                content_b64: b64_encode(b"PRIVATE KEY"),
            }],
        }
    }

    #[test]
    fn encrypt_decrypt_roundtrip_and_wrong_password() {
        let payload = sample_payload();
        let bytes = encrypt_backup("password-kuat", &payload).unwrap();
        assert!(bytes.starts_with(MAGIC));
        assert!(!bytes.windows(7).any(|w| w == b"rahasia"));
        let back = decrypt_backup("password-kuat", &bytes).unwrap();
        assert_eq!(back.accounts.len(), 1);
        assert_eq!(back.proxies[0]["pass"], "rahasia");
        assert_eq!(back.vps["profiles"][0]["secret"], "pw");

        let wrong = decrypt_backup("password-salah", &bytes);
        assert!(wrong.is_err());

        // Tampered ciphertext must fail authentication.
        let mut tampered = bytes.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(decrypt_backup("password-kuat", &tampered).is_err());

        // Too-short passwords are refused.
        assert!(encrypt_backup("pendek", &payload).is_err());

        // Header inspection works without the password and rejects non-backups.
        let info = inspect_file(&bytes).unwrap();
        assert_eq!(info.version, 1);
        assert!(inspect_file(b"bukan backup").is_err());
        assert!(inspect_file(&bytes[..bytes.len() - 1]).is_ok());
        assert!(inspect_file(&bytes[..MAGIC.len() + 4]).is_err());
    }

    #[test]
    fn write_payload_then_reload_and_undo() {
        let data = temp_dir("write");
        let payload = sample_payload();
        let summary = write_payload(&data, &payload).unwrap();
        assert_eq!(summary.accounts, 1);
        assert_eq!(summary.proxies, 1);
        assert_eq!(summary.profiles, 1);
        assert_eq!(summary.keys, 1);

        // Secrets are sealed on disk, never stored in clear text.
        let pool = fs::read_to_string(data.join("pool.json")).unwrap();
        assert!(pool.contains("passEnc"));
        assert!(!pool.contains("rahasia"));
        let vps = fs::read_to_string(data.join("vps.json")).unwrap();
        assert!(vps.contains("secretEnc"));
        let accounts = AccountStore::load(&data);
        assert_eq!(accounts.get("a1").unwrap().email, "bejo@example.com");
        let _ = ProxyStore::load(&data);
        let _ = VpsStore::load(&data);
        let _ = SettingsStore::load(&data);

        // Undo snapshot of this state, then overwrite with an empty backup.
        snapshot_undo(&data).unwrap();
        assert!(undo_available(&data));
        let empty = BackupPayload::default();
        write_payload(&data, &empty).unwrap();
        assert!(AccountStore::load(&data).list().is_empty());

        apply_undo(&data).unwrap();
        assert!(!undo_available(&data));
        let restored = AccountStore::load(&data);
        assert_eq!(restored.get("a1").unwrap().label, "Bejo");
    }

    #[test]
    fn restore_writes_keys_only_inside_keys_dir() {
        let data = temp_dir("traversal");
        let outside = data.parent().unwrap().join("musecore-backup-escape.bat");
        let _ = fs::remove_file(&outside);
        let mut payload = sample_payload();
        payload.keys = vec![
            BackupKey {
                original_path: outside.to_string_lossy().to_string(),
                file_name: "..\\..\\escape.bat".into(),
                content_b64: b64_encode(b"EVIL"),
            },
            BackupKey {
                original_path: "".into(),
                file_name: "id_ed25519".into(),
                content_b64: b64_encode(b"PRIVATE KEY"),
            },
        ];
        write_payload(&data, &payload).unwrap();
        // The traversal target outside the data dir must never be created.
        assert!(!outside.exists());
        assert!(data.join("keys").join("id_ed25519").is_file());
        // Unsafe names are dropped; the key falls back to a safe generated name.
        assert!(data.join("keys").join("id_key_1").is_file());
        // A payload with a broken store is refused before touching live files.
        let mut broken = sample_payload();
        broken.vps = serde_json::json!({ "profiles": "not-an-array" });
        assert!(write_payload(&data, &broken).is_err());
        assert_eq!(AccountStore::load(&data).list().len(), 1);
    }

    #[test]
    fn mrbak_envelope_matches_android_and_rejects_wrong_password() {
        // Envelope persis Android: JSON magic MUSEROOM-BACKUP, 210k iterasi.
        assert!(inspect_mrbak(b"bukan cadangan").is_err());
        assert!(inspect_mrbak(br#"{"magic":"LAIN","format":1,"iterations":210000}"#).is_err());
        assert!(inspect_mrbak(br#"{"magic":"MUSEROOM-BACKUP","format":1,"iterations":10}"#).is_err());
        #[cfg(windows)]
        {
            let payload = serde_json::json!({
                "format": 1, "createdAt": "2027-01-02 15:00",
                "settings": {"theme": "dark"},
                "groups": [{"id":"g1","name":"proxy006","apiKey":"kunci-rahasia"}],
                "proxies": [{"id":"p1","groupId":"g1","host":"1.2.3.4","port":8080,"username":"u","password":"pw","stale":false}],
                "vpns": [],
                "accounts": [{"id":"a1","name":"pejuangcuan","slot":1,"proxyId":"p1","noProxy":false,"vpnId":"","keepAwake":true,"localeMode":"auto","localePreset":"","avatarManual":false,"avatarPngB64":""}],
            });
            let bytes = encrypt_mrbak("password-kuat", &payload).unwrap();
            let envelope: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(envelope["magic"], "MUSEROOM-BACKUP");
            assert_eq!(envelope["iterations"], 210_000);
            assert!(!String::from_utf8_lossy(&bytes).contains("kunci-rahasia"));
            let back = decrypt_mrbak("password-kuat", &bytes).unwrap();
            assert_eq!(back["accounts"][0]["name"], "pejuangcuan");
            assert!(decrypt_mrbak("password-salah", &bytes).is_err());
            // Gabung ke folder kosong: akun+proxy+grup masuk, rahasia tersegel.
            let data = temp_dir("mrbak");
            let summary = apply_mrbak(&data, &back, false).unwrap();
            assert_eq!(summary.accounts, 1);
            assert_eq!(summary.proxies, 1);
            let pool = fs::read_to_string(data.join("pool.json")).unwrap();
            assert!(pool.contains("passEnc") && !pool.contains("\"pw\""));
            let groups = fs::read_to_string(data.join("quota-groups.json")).unwrap();
            assert!(!groups.contains("kunci-rahasia"));
            // Gabung kedua: nama sama dilewati, tidak duplikat.
            let again = apply_mrbak(&data, &back, false).unwrap();
            assert_eq!(again.accounts, 0);
            assert_eq!(again.proxies, 0);
        }
    }
}
