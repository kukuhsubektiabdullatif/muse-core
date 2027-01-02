//! Cadangan seragam HP <-> PC (`.mrbak`, format MuseRoom Android):
//! envelope JSON magic MUSEROOM-BACKUP, PBKDF2-HMAC-SHA256 210.000
//! iterasi, AES-256-GCM lewat Windows CNG (tanpa crate tambahan).
//! Format cadangan lama sudah dibuang; hanya `.mrbak` yang hidup.
//! Sebelum impor, data yang ada disalin ke `backup-undo/` supaya bisa
//! dibatalkan dengan satu klik.

use crate::accounts::AccountStore;
use crate::proxies::ProxyStore;
use crate::secrets::{b64_decode, b64_encode, seal, unseal};
use crate::settings::{AppSettings, SettingsStore};
use crate::vps::VpsStore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MIN_PASSWORD_LEN: usize = 8;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
const UNDO_DIR: &str = "backup-undo";
const UNDO_MANIFEST: &str = "undo.json";
/// Data files copied into the undo snapshot.
const DATA_FILES: [&str; 5] = [
    "accounts.json",
    "pool.json",
    "vps.json",
    "settings.json",
    "quota-groups.json",
];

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
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct UndoManifest {
    created_at: String,
    files: Vec<String>,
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

// ---------------------------------------------------------------------------
// Payload build / apply
// ---------------------------------------------------------------------------

/// Builds the backup payload from the live stores. Secrets are unsealed so the
/// backup can be restored on another machine/user; the whole payload is then
/// encrypted with the backup password.
pub fn build_payload(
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
    if let Some(profiles) = vps_json.get_mut("profiles").and_then(|v| v.as_array_mut()) {
        for item in profiles.iter_mut() {
            let Some(obj) = item.as_object_mut() else { continue };
            // .conf WireGuard dibuka dari segel DPAPI; seluruh payload lalu
            // dienkripsi password cadangan.
            let plain = obj
                .remove("secretEnc")
                .and_then(|v| v.as_str().map(str::to_string))
                .and_then(|stored| unseal(&stored))
                .unwrap_or_default();
            obj.insert("secret".into(), serde_json::Value::String(plain));
        }
    }

    Ok(BackupPayload {
        app_version: app_version.to_string(),
        created_at: now_iso(),
        accounts: accounts_json.as_array().cloned().unwrap_or_default(),
        proxies: proxies.as_array().cloned().unwrap_or_default(),
        vps: vps_json,
        settings: settings.get(),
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
        keys: 0,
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

/// Writes the payload back into the data dir (secrets re-sealed with
/// DPAPI). The caller reloads the stores after. The whole payload is
/// validated before anything is written; profil non-WireGuard dari
/// cadangan lama dibuang, bukan dipulihkan.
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

    // VPN: hanya profil WireGuard yang dipulihkan; `secret` (.conf) ->
    // tersegel `secretEnc`. Cadangan lama tidak pernah auto-connect.
    let mut vps = payload.vps.clone();
    if let Some(obj) = vps.as_object_mut() {
        obj.insert("autoConnect".into(), serde_json::Value::Bool(false));
    }
    if let Some(profiles) = vps.get_mut("profiles").and_then(|v| v.as_array_mut()) {
        profiles.retain(|item| {
            item.get("mode").and_then(|v| v.as_str()) == Some("wireguard")
        });
        for item in profiles.iter_mut() {
            let Some(obj) = item.as_object_mut() else { continue };
            let plain = obj
                .remove("secret")
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default();
            obj.remove("secretEnc");
            // Field warisan mode lama tidak ikut ditulis ulang.
            for legacy in ["user", "auth", "keyPath"] {
                obj.remove(legacy);
            }
            if let Some(sealed) = seal(&plain) {
                obj.insert("secretEnc".into(), serde_json::Value::String(sealed));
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

/// Copies the current data files into `backup-undo/` before an import
/// overwrites them.
pub fn snapshot_undo(data_dir: &Path) -> Result<(), String> {
    let dir = undo_dir(data_dir);
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
    fs::create_dir_all(&dir).map_err(|e| format!("gagal membuat folder undo: {e}"))?;
    let mut manifest = UndoManifest { created_at: now_iso(), ..Default::default() };
    for name in DATA_FILES {
        let src = data_dir.join(name);
        if src.is_file() {
            fs::copy(&src, dir.join(name)).map_err(|e| format!("gagal menyalin {name}: {e}"))?;
            manifest.files.push(name.to_string());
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
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

// ---------------------------------------------------------------------------
// Encryption (PBKDF2-SHA256 + AES-256-GCM via Windows CNG)
// ---------------------------------------------------------------------------

/// Info envelope cadangan, dibaca sebelum UI meminta password.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileInfo {
    pub version: u32,
    pub created_at: String,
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
        Err("cadangan hanya didukung di Windows".into())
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
    Err("cadangan hanya didukung di Windows".into())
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
    Err("cadangan hanya didukung di Windows".into())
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
// kehilangan VPN/pengaturan desktop. Sesi login tidak ikut di kedua arah.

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
    let desktop = build_payload(accounts, pool, vps, settings, app_version)?;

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
                "vpnId": a.vps_id.clone().unwrap_or_default(), "keepAwake": !a.asleep,
                "localeMode": if a.locale.is_empty() { "auto" } else { "manual" },
                "localePreset": a.locale,
                "avatarManual": false, "avatarPngB64": "",
            })
        })
        .collect();

    // Profil VPN WireGuard: .conf dibuka dari segel DPAPI, bentuknya
    // persis vpns Android ({id,name,conf,endpoint}).
    let mut vpns = Vec::new();
    for profile in &vps.raw().profiles {
        let conf = profile
            .secret_enc
            .as_deref()
            .and_then(unseal)
            .unwrap_or_default();
        if conf.is_empty() {
            continue;
        }
        let endpoint = crate::wireguard::parse_conf(&conf)
            .map(|info| info.endpoint)
            .unwrap_or_else(|| format!("{}:{}", profile.host, profile.port));
        vpns.push(serde_json::json!({
            "id": profile.id, "name": profile.name,
            "conf": conf, "endpoint": endpoint,
        }));
    }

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
        "vpns": vpns,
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
/// tidak diduplikat. Profil VPN WireGuard dari HP menjadi profil VPN
/// desktop yang benar-benar bisa jalan (vps.json, .conf tersegel DPAPI).
/// Pemanggil wajib snapshot undo + berhentiin view dulu.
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
            write_imported_vpns(data_dir, payload, replace)?;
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

    // Profil VPN dulu supaya akun bisa dipetakan ke profil hasil impor.
    let vpn_map = write_imported_vpns(data_dir, payload, replace)?;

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
            vps_id: vpn_map.get(&str_field(&a, "vpnId")).cloned(),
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

/// Tulis profil VPN .mrbak ke vps.json sebagai profil WireGuard nyata
/// (.conf tersegel DPAPI), kembalikan peta id lama -> id tersimpan.
/// Gabung: profil dengan .conf sama tidak diduplikat. .conf rusak
/// dilewati (tidak pernah jadi profil mati yang membingungkan).
fn write_imported_vpns(
    data_dir: &Path,
    payload: &serde_json::Value,
    replace: bool,
) -> Result<std::collections::HashMap<String, String>, String> {
    let vpns = payload.get("vpns").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let path = data_dir.join("vps.json");
    let mut state: serde_json::Value = if replace {
        serde_json::json!({"profiles": [], "selected": null, "required": false, "autoConnect": false})
    } else {
        fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| serde_json::json!({"profiles": [], "selected": null, "required": false, "autoConnect": false}))
    };
    let mut map: std::collections::HashMap<String, String> = Default::default();
    if vpns.is_empty() {
        if replace {
            let text = serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?;
            atomic_write(&path, text.as_bytes())?;
        }
        return Ok(map);
    }
    let profiles = state
        .get_mut("profiles")
        .and_then(|v| v.as_array_mut())
        .ok_or_else(|| "Data VPN di PC ini rusak, impor dibatalkan.".to_string())?;
    // .conf yang sudah ada (dibuka dari segel) untuk dedupe gabung.
    let existing_confs: Vec<(String, String)> = profiles
        .iter()
        .map(|p| {
            (
                str_field(p, "id"),
                p.get("secretEnc").and_then(|v| v.as_str()).and_then(unseal).unwrap_or_default(),
            )
        })
        .collect();
    for v in &vpns {
        let conf = str_field(v, "conf");
        let Some(info) = crate::wireguard::parse_conf(&conf) else {
            continue;
        };
        if let Some((existing_id, _)) = existing_confs.iter().find(|(_, c)| *c == conf) {
            map.insert(str_field(v, "id"), existing_id.clone());
            continue;
        }
        let taken: Vec<serde_json::Value> = profiles.clone();
        let new_id = unique_id(&str_field(v, "id"), &taken, "vpn");
        let (host, port) = crate::wireguard::endpoint_host_port(&info.endpoint);
        let name = {
            let n = str_field(v, "name");
            if n.trim().is_empty() { "VPN".to_string() } else { n }
        };
        profiles.push(serde_json::json!({
            "id": new_id, "name": name, "mode": "wireguard",
            "host": host, "port": port, "localPort": 0,
            "secretEnc": seal(&conf),
            "lockAt": null, "lockWaktu": null,
            "dipakaiOleh": [], "dipakai": null,
            "negara": "", "negaraOtomatis": false,
        }));
        map.insert(str_field(v, "id"), new_id);
    }
    if state.get("selected").map(|v| v.is_null()).unwrap_or(true) {
        if let Some(first) = state
            .get("profiles")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
        {
            let first_id = str_field(first, "id");
            if let Some(obj) = state.as_object_mut() {
                obj.insert("selected".into(), serde_json::Value::String(first_id));
            }
        }
    }
    let text = serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?;
    atomic_write(&path, text.as_bytes())?;
    Ok(map)
}

/// Serap simpanan lama `vpns-imported.json` (profil VPN hasil impor
/// .mrbak sebelum desktop punya runner WireGuard) menjadi profil VPN
/// nyata di vps.json, lalu hapus berkas simpanan matinya. Dipanggil
/// sekali saat aplikasi mulai; tidak ada berkas = tidak ada kerja.
pub fn absorb_imported_vpns(data_dir: &Path) {
    let path = data_dir.join("vpns-imported.json");
    let Ok(text) = fs::read_to_string(&path) else {
        return;
    };
    let stored: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap_or_default();
    let vpns: Vec<serde_json::Value> = stored
        .iter()
        .map(|v| {
            serde_json::json!({
                "id": str_field(v, "id"),
                "name": str_field(v, "name"),
                "conf": v.get("sealedConf").and_then(|x| x.as_str()).and_then(unseal).unwrap_or_default(),
                "endpoint": str_field(v, "endpoint"),
            })
        })
        .collect();
    let payload = serde_json::json!({ "vpns": vpns });
    if write_imported_vpns(data_dir, &payload, false).is_ok() {
        let _ = fs::remove_file(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("museroom-backup-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_payload() -> BackupPayload {
        BackupPayload {
            app_version: "1.2.0".into(),
            created_at: "2027-01-02T00:00:00Z".into(),
            accounts: vec![serde_json::json!({"id":"a1","label":"Bejo","email":"bejo@example.com","siap":true})],
            proxies: vec![serde_json::json!({"id":"p1","host":"1.2.3.4","port":8080,"skema":"socks5","user":"u","pass":"rahasia"})],
            vps: serde_json::json!({"profiles":[
                {"id":"v1","name":"Jepang","mode":"wireguard","host":"jp.example.com","port":51820,"secret":crate::wireguard::tests::DUMMY_CONF},
                {"id":"lama","name":"Lama","mode":"ssh","host":"1.2.3.4","port":22,"user":"root","secret":"pw"}
            ],"selected":"v1","required":false,"autoConnect":true}),
            settings: AppSettings::default(),
        }
    }

    #[test]
    fn write_payload_seals_secrets_drops_legacy_and_undo_works() {
        let data = temp_dir("write");
        let payload = sample_payload();
        let summary = write_payload(&data, &payload).unwrap();
        assert_eq!(summary.accounts, 1);
        assert_eq!(summary.proxies, 1);

        let pool = fs::read_to_string(data.join("pool.json")).unwrap();
        assert!(pool.contains("passEnc"));
        assert!(!pool.contains("rahasia"));
        let vps = fs::read_to_string(data.join("vps.json")).unwrap();
        assert!(vps.contains("secretEnc"));
        assert!(!vps.contains("PrivateKey"), ".conf tidak boleh tampil polos");
        // Profil lama non-WireGuard dibuang, autoConnect dimatikan.
        assert!(!vps.contains("\"lama\""));
        assert!(vps.contains("\"autoConnect\": false"));
        let store = VpsStore::load(&data);
        assert_eq!(store.view().profiles.len(), 1);
        assert_eq!(store.view().profiles[0].name, "Jepang");
        assert_eq!(AccountStore::load(&data).get("a1").unwrap().email, "bejo@example.com");

        // Undo: snapshot keadaan ini, timpa kosong, batalkan.
        snapshot_undo(&data).unwrap();
        assert!(undo_available(&data));
        write_payload(&data, &BackupPayload::default()).unwrap();
        assert!(AccountStore::load(&data).list().is_empty());
        apply_undo(&data).unwrap();
        assert!(!undo_available(&data));
        assert_eq!(AccountStore::load(&data).get("a1").unwrap().label, "Bejo");

        // Payload rusak ditolak sebelum menyentuh file hidup.
        let mut broken = sample_payload();
        broken.vps = serde_json::json!({ "profiles": "not-an-array" });
        assert!(write_payload(&data, &broken).is_err());
        assert_eq!(AccountStore::load(&data).list().len(), 1);
    }

    #[test]
    fn mrbak_envelope_matches_android_and_rejects_wrong_password() {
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
                "vpns": [{"id":"vpn1","name":"Jepang","conf":crate::wireguard::tests::DUMMY_CONF,"endpoint":"jp-free-01.protonvpn.net:51820"}],
                "accounts": [{"id":"a1","name":"pejuangcuan","slot":1,"proxyId":"p1","noProxy":false,"vpnId":"vpn1","keepAwake":true,"localeMode":"auto","localePreset":"","avatarManual":false,"avatarPngB64":""}],
            });
            let bytes = encrypt_mrbak("password-kuat", &payload).unwrap();
            let envelope: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(envelope["magic"], "MUSEROOM-BACKUP");
            assert_eq!(envelope["iterations"], 210_000);
            assert!(!String::from_utf8_lossy(&bytes).contains("kunci-rahasia"));
            assert!(encrypt_mrbak("pendek", &payload).is_err());
            let back = decrypt_mrbak("password-kuat", &bytes).unwrap();
            assert_eq!(back["accounts"][0]["name"], "pejuangcuan");
            assert!(decrypt_mrbak("password-salah", &bytes).is_err());
            // Gabung ke folder kosong: akun+proxy+grup+VPN masuk, rahasia tersegel,
            // profil VPN jadi profil WireGuard nyata dan akun terpetakan ke sana.
            let data = temp_dir("mrbak");
            let summary = apply_mrbak(&data, &back, false).unwrap();
            assert_eq!(summary.accounts, 1);
            assert_eq!(summary.proxies, 1);
            let pool = fs::read_to_string(data.join("pool.json")).unwrap();
            assert!(pool.contains("passEnc") && !pool.contains("\"pw\""));
            let groups = fs::read_to_string(data.join("quota-groups.json")).unwrap();
            assert!(!groups.contains("kunci-rahasia"));
            let vps = VpsStore::load(&data);
            assert_eq!(vps.view().profiles.len(), 1);
            assert_eq!(vps.view().profiles[0].name, "Jepang");
            assert!(vps.view().profiles[0].has_secret);
            let accounts = AccountStore::load(&data);
            assert_eq!(
                accounts.list()[0].vps_id.as_deref(),
                Some(vps.view().profiles[0].id.as_str())
            );
            // Gabung kedua: nama sama dilewati, VPN sama tidak diduplikat.
            let again = apply_mrbak(&data, &back, false).unwrap();
            assert_eq!(again.accounts, 0);
            assert_eq!(again.proxies, 0);
            assert_eq!(VpsStore::load(&data).view().profiles.len(), 1);
        }
    }
}
