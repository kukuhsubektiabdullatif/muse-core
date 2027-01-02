//! Account persistence — the Rust counterpart of the Electron `AccountStore`.
//!
//! One JSON file (`accounts.json`) inside the app data directory. Every account
//! keeps its own "session" directory (WebView2 user-data folder) instead of an
//! Electron `persist:` partition; that is what isolates logins.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MUSE_URL: &str = "https://muse.ai";

/// The 8 avatar colours (same ids as the UI swatches).
pub const AVATAR_COLORS: [&str; 8] = [
    "arang",
    "biru",
    "hutan",
    "plum",
    "burgundi",
    "hijau_laut",
    "tanah",
    "baja",
];
/// Manual account status choices; `None` follows the detected login state.
pub const STATUS_MANUALS: [&str; 3] = ["aktif", "daftar_tunggu", "belum_login"];
/// Custom avatar photo limit (feature #3: JPEG ≤ 256 KB).
pub const MAX_AVATAR_PHOTO_BYTES: usize = 256 * 1024;

pub fn default_avatar_color() -> String {
    "arang".into()
}

fn validate_avatar_color(value: &str) -> Result<(), String> {
    if AVATAR_COLORS.contains(&value) {
        Ok(())
    } else {
        Err("Warna avatar tidak valid".into())
    }
}

fn validate_status_manual(value: &str) -> Result<(), String> {
    if STATUS_MANUALS.contains(&value) {
        Ok(())
    } else {
        Err("Status manual tidak valid".into())
    }
}

/// Validates a custom avatar photo data URL (`data:image/jpeg;base64,...`):
/// JPEG magic bytes and at most 256 KB. Returns the decoded bytes.
pub fn decode_avatar_photo(data_url: &str) -> Result<Vec<u8>, String> {
    let body = data_url
        .strip_prefix("data:image/jpeg;base64,")
        .ok_or_else(|| "Foto harus berformat JPEG".to_string())?;
    if body.is_empty() {
        return Err("Foto kosong".into());
    }
    let bytes = crate::secrets::b64_decode(body).ok_or_else(|| "Data foto tidak valid".to_string())?;
    if bytes.is_empty() {
        return Err("Foto kosong".into());
    }
    if bytes.len() > MAX_AVATAR_PHOTO_BYTES {
        return Err("Ukuran foto melebihi 256 KB".into());
    }
    if bytes.len() < 3 || bytes[0] != 0xFF || bytes[1] != 0xD8 || bytes[2] != 0xFF {
        return Err("Foto harus berformat JPEG".into());
    }
    Ok(bytes)
}

/// Usage / quota snapshot read from Muse's subscription action (fitur usage).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountUsage {
    /// Plan label from Muse (e.g. "Free plan" / tier name).
    pub plan: String,
    /// Quota percentage used (0..100 as reported).
    pub percent_used: f64,
    /// "SUFFICIENT" / "EXHAUSTED" / ...
    pub quota_status: Option<String>,
    /// Unix seconds when the quota resets.
    pub resets_at: Option<i64>,
    /// Server subtitle, e.g. "Weekly limit resets on Dec 27".
    pub status_subtitle: Option<String>,
    /// Server label, e.g. "0% used".
    pub used_label: Option<String>,
    /// Additional tokens row (topup).
    pub topup_label: Option<String>,
    pub topup_value_label: Option<String>,
    pub topup_balance: Option<i64>,
    pub topup_total: Option<i64>,
    /// ISO timestamp of the scan.
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Account {
    pub id: String,
    pub label: String,
    /// Login email of the Muse account (used for duplicate checks + login autofill).
    pub email: String,
    /// Latest Muse usage/quota snapshot (refreshed by the usage scheduler).
    pub usage: Option<AccountUsage>,
    /// Avatar as a data URL, captured from the logged-in Muse account.
    pub avatar: Option<String>,
    /// Chosen avatar colour (one of `AVATAR_COLORS`).
    pub avatar_color: String,
    /// Custom JPEG photo data URL (≤ 256 KB), takes priority over `avatar`.
    pub avatar_photo: Option<String>,
    /// Manual account status override (`aktif` / `daftar_tunggu` / `belum_login`).
    pub status_manual: Option<String>,
    /// The one "Dipantau" (focal) account for the session monitor.
    pub focal: bool,
    /// ISO timestamp of the last time the account was opened.
    pub last_opened_at: Option<String>,
    /// ISO timestamp of the last account activity (open, new reply, login change).
    pub last_activity_at: Option<String>,
    /// Folder name of this account's WebView2 profile, inside `sessions/`.
    pub partition: String,
    /// Last URL visited in this account.
    pub last_url: String,
    pub logged_in: bool,
    /// Profile name read from Muse ("Wakwaw"), used as label unless edited.
    pub profile_name: Option<String>,
    /// True once the user renamed the account; stops auto-relabeling.
    pub name_edited: bool,
    pub unread: i32,
    /// Tabs stopped to free RAM, login data kept.
    pub asleep: bool,
    /// Proxy pool entry held by this account (`None` = direct connection).
    pub proxy_id: Option<String>,
    /// VPS profile routed by this account (`None` = pool/direct only).
    pub vps_id: Option<String>,
    /// IANA timezone the account's Muse views report (empty = follow the
    /// exit country of its route: VPS profile country, else proxy country).
    pub timezone: String,
    /// BCP-47 locale the account's views report (empty = follow the exit
    /// country of its route, same source as the automatic timezone).
    #[serde(default)]
    pub locale: String,
    /// `false` while the add-account popup is still open: not listed, no tab.
    pub siap: bool,
}

impl Default for Account {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            email: String::new(),
            usage: None,
            avatar: None,
            avatar_color: default_avatar_color(),
            avatar_photo: None,
            status_manual: None,
            focal: false,
            last_opened_at: None,
            last_activity_at: None,
            partition: String::new(),
            last_url: MUSE_URL.to_string(),
            logged_in: false,
            profile_name: None,
            name_edited: false,
            unread: 0,
            asleep: false,
            proxy_id: None,
            vps_id: None,
            timezone: String::new(),
            locale: String::new(),
            siap: true,
        }
    }
}

impl Account {
    /// Fields that were never stored get safe defaults (old files, new fields).
    /// Returns true when the stored value actually changed (needs saving).
    fn backfill(&mut self) -> bool {
        let before = (
            self.label.clone(),
            self.profile_name.clone(),
            self.partition.clone(),
            self.id.clone(),
            self.last_url.clone(),
            self.avatar_color.clone(),
            self.status_manual.clone(),
            self.avatar_photo.clone(),
        );
        if self.id.is_empty() {
            self.id = new_id();
        }
        if self.partition.is_empty() {
            self.partition = format!("muse-{}", self.id);
        }
        if self.last_url.is_empty() {
            self.last_url = MUSE_URL.to_string();
        }
        if !AVATAR_COLORS.contains(&self.avatar_color.as_str()) {
            self.avatar_color = default_avatar_color();
        }
        if let Some(status) = &self.status_manual {
            if !STATUS_MANUALS.contains(&status.as_str()) {
                self.status_manual = None;
            }
        }
        if self.avatar_photo.is_some() && decode_avatar_photo(self.avatar_photo.as_deref().unwrap_or("")).is_err() {
            self.avatar_photo = None;
        }
        if !self.timezone.trim().is_empty() {
            match crate::timezone::normalize(&self.timezone) {
                Some(tz) => self.timezone = tz,
                None => self.timezone = String::new(),
            }
        }
        if !self.locale.trim().is_empty() {
            match crate::timezone::normalize_locale(&self.locale) {
                Some(loc) => self.locale = loc,
                None => self.locale = String::new(),
            }
        }
        if self.label.is_empty() {
            self.label = format!("Akun {}", &self.id[..4.min(self.id.len())]);
        }
        // Earlier builds missed the em/en dash in the title prefix regex, so
        // the whole "Chat — <name>" title was stored as the profile name (and
        // label). Strip that prefix now unless the user renamed the account.
        if !self.name_edited {
            self.label = strip_title_prefix(&self.label);
        }
        if let Some(name) = &self.profile_name {
            let cleaned = strip_title_prefix(name);
            self.profile_name = Some(cleaned);
        }
        before
            != (
                self.label.clone(),
                self.profile_name.clone(),
                self.partition.clone(),
                self.id.clone(),
                self.last_url.clone(),
                self.avatar_color.clone(),
                self.status_manual.clone(),
                self.avatar_photo.clone(),
            )
    }
}

/// Removes a Muse document-title prefix (`Chat — `, `Chat – `, `Chat - `) from
/// a stored profile name / label (same rule as the profile scan).
fn strip_title_prefix(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 4 && trimmed[..4].eq_ignore_ascii_case("chat") {
        let rest = trimmed[4..].trim_start();
        if let Some(after) = rest.strip_prefix(['—', '–', '-']) {
            let name = after.trim();
            if !name.is_empty() {
                return name.to_string();
            }
        }
    }
    trimmed.to_string()
}

/// Fields the UI is allowed to change. `None` means "leave as is".
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountPatch {
    pub label: Option<String>,
    /// Account email; empty string clears it.
    pub email: Option<String>,
    pub avatar: Option<Option<String>>,
    /// One of `AVATAR_COLORS`.
    pub avatar_color: Option<String>,
    /// JPEG data URL (validated ≤ 256 KB); empty string removes the photo.
    pub avatar_photo: Option<String>,
    /// Manual status (`aktif` / `daftar_tunggu` / `belum_login`); empty clears.
    pub status_manual: Option<String>,
    pub focal: Option<bool>,
    pub last_opened_at: Option<String>,
    pub last_activity_at: Option<String>,
    /// `Some(Some(info))` = new snapshot, `Some(None)` = clear.
    pub usage: Option<Option<AccountUsage>>,
    pub last_url: Option<String>,
    pub logged_in: Option<bool>,
    pub profile_name: Option<Option<String>>,
    pub name_edited: Option<bool>,
    pub unread: Option<i32>,
    pub asleep: Option<bool>,
    pub proxy_id: Option<Option<String>>,
    pub vps_id: Option<Option<String>>,
    /// IANA timezone id; empty string clears (auto = follow the route country).
    pub timezone: Option<String>,
    /// BCP-47 locale; empty string clears (auto = follow the route country).
    pub locale: Option<String>,
    pub siap: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountInput {
    pub label: Option<String>,
    pub avatar: Option<String>,
    /// Defaults to `false`: a new account waits for the connection popup.
    pub siap: Option<bool>,
    pub avatar_color: Option<String>,
}

pub struct AccountStore {
    file: PathBuf,
    accounts: Vec<Account>,
}

impl AccountStore {
    /// Loads `accounts.json`, tolerating a missing or broken file (starts empty).
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("accounts.json");
        let loaded = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<Account>>(&text).ok());
        let (list, changed) = match loaded {
            Some(mut list) => {
                let mut changed = false;
                // Old records may miss newer fields; `default` above fills them in.
                for account in &mut list {
                    changed |= account.backfill();
                }
                (list, changed)
            }
            None => (Vec::new(), false),
        };
        // Healed records (stripped title prefix / filled defaults) are saved
        // back once so the stored file matches what the UI now shows.
        let store = Self { file, accounts: list };
        if changed {
            let _ = store.save();
        }
        store
    }

    fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(&self.accounts)?;
        // Atomic write: a power cut mid-write must not leave a torn JSON
        // (accounts.json would then read as empty and every account would
        // disappear). Write a sibling temp file and replace in one rename.
        let tmp = self.file.with_extension("json.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &self.file)
    }

    /// Accounts the UI may show: still-unconfirmed ones are hidden.
    pub fn list(&self) -> Vec<&Account> {
        self.accounts.iter().filter(|a| a.siap).collect()
    }

    /// Every stored account, hidden unconfirmed ones included (timezone lookups).
    pub fn all_ids(&self) -> Vec<String> {
        self.accounts.iter().map(|a| a.id.clone()).collect()
    }

    /// One account by id, confirmed or not.
    pub fn get(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn create(&mut self, input: AccountInput) -> std::io::Result<Account> {
        let id = new_id();
        let label = match input.label.map(|l| l.trim().to_string()) {
            Some(l) if !l.is_empty() => l,
            _ => format!("Akun {}", self.list().len() + 1),
        };
        let avatar_color = match input.avatar_color {
            Some(color) if !color.is_empty() => {
                validate_avatar_color(&color).map_err(invalid_input)?;
                color
            }
            _ => default_avatar_color(),
        };
        let account = Account {
            partition: format!("muse-{}", id),
            label,
            avatar: input.avatar,
            avatar_color,
            id,
            siap: input.siap.unwrap_or(false),
            ..Account::default()
        };
        self.accounts.push(account.clone());
        self.save()?;
        Ok(account)
    }

    pub fn update(&mut self, id: &str, patch: AccountPatch) -> std::io::Result<Option<Account>> {
        let Some(index) = self.accounts.iter().position(|a| a.id == id) else {
            return Ok(None);
        };
        if patch.focal == Some(true) {
            // Only one account can be "Dipantau" at a time.
            for other in self.accounts.iter_mut() {
                other.focal = false;
            }
        }
        if let Some(email) = &patch.email {
            let trimmed = email.trim();
            if !trimmed.is_empty() {
                // Same address on two accounts is refused; Gmail alias variants are
                // only warned about in the UI (still a different login flow).
                let taken = self.accounts.iter().enumerate().any(|(i, other)| {
                    i != index && other.email.trim().eq_ignore_ascii_case(trimmed)
                });
                if taken {
                    return Err(invalid_input("Email ini sudah dipakai akun lain".into()));
                }
            }
        }
        let account = &mut self.accounts[index];
        if let Some(label) = patch.label {
            let trimmed = label.trim();
            if !trimmed.is_empty() {
                account.label = trimmed.to_string();
            }
        }
        if let Some(email) = patch.email {
            account.email = email.trim().to_string();
        }
        if let Some(avatar) = patch.avatar {
            account.avatar = avatar;
        }
        if let Some(color) = patch.avatar_color {
            validate_avatar_color(&color).map_err(invalid_input)?;
            account.avatar_color = color;
        }
        if let Some(photo) = patch.avatar_photo {
            if photo.trim().is_empty() {
                account.avatar_photo = None;
            } else {
                decode_avatar_photo(&photo).map_err(invalid_input)?;
                account.avatar_photo = Some(photo);
            }
        }
        if let Some(status) = patch.status_manual {
            if status.trim().is_empty() {
                account.status_manual = None;
            } else {
                validate_status_manual(&status).map_err(invalid_input)?;
                account.status_manual = Some(status);
            }
        }
        if let Some(focal) = patch.focal {
            account.focal = focal;
        }
        if let Some(when) = patch.last_opened_at {
            account.last_opened_at = Some(when);
        }
        if let Some(when) = patch.last_activity_at {
            account.last_activity_at = Some(when);
        }
        if let Some(usage) = patch.usage {
            account.usage = usage;
        }
        if let Some(url) = patch.last_url {
            account.last_url = url;
        }
        if let Some(v) = patch.logged_in {
            account.logged_in = v;
        }
        if let Some(v) = patch.profile_name {
            account.profile_name = v;
        }
        if let Some(v) = patch.name_edited {
            account.name_edited = v;
        }
        if let Some(v) = patch.unread {
            account.unread = v;
        }
        if let Some(v) = patch.asleep {
            account.asleep = v;
        }
        if let Some(v) = patch.proxy_id {
            account.proxy_id = v;
        }
        if let Some(v) = patch.vps_id {
            account.vps_id = v;
        }
        if let Some(tz) = patch.timezone {
            if tz.trim().is_empty() {
                account.timezone = String::new();
            } else {
                let id = crate::timezone::normalize(&tz)
                    .ok_or_else(|| invalid_input("Zona waktu tidak valid".into()))?;
                account.timezone = id;
            }
        }
        if let Some(loc) = patch.locale {
            if loc.trim().is_empty() {
                account.locale = String::new();
            } else {
                account.locale = crate::timezone::normalize_locale(&loc)
                    .ok_or_else(|| invalid_input("Bahasa tidak valid".into()))?;
            }
        }
        if let Some(v) = patch.siap {
            account.siap = v;
        }
        let updated = account.clone();
        self.save()?;
        Ok(Some(updated))
    }

    /// Sets `last_opened_at` to the current UTC time (ISO) and returns the record.
    pub fn mark_opened(&mut self, id: &str) -> std::io::Result<Option<Account>> {
        let Some(account) = self.accounts.iter_mut().find(|a| a.id == id) else {
            return Ok(None);
        };
        account.last_opened_at = Some(crate::proxies::now_iso());
        account.last_activity_at = account.last_opened_at.clone();
        let updated = account.clone();
        self.save()?;
        Ok(Some(updated))
    }

    /// Records activity (new reply, login change) for the session monitor's
    /// "activity order" list. Saves when the account exists.
    pub fn note_activity(&mut self, id: &str) -> std::io::Result<Option<Account>> {
        let Some(account) = self.accounts.iter_mut().find(|a| a.id == id) else {
            return Ok(None);
        };
        account.last_activity_at = Some(crate::proxies::now_iso());
        let updated = account.clone();
        self.save()?;
        Ok(Some(updated))
    }

    pub fn remove(&mut self, id: &str) -> std::io::Result<Option<Account>> {
        let Some(index) = self.accounts.iter().position(|a| a.id == id) else {
            return Ok(None);
        };
        let removed = self.accounts.remove(index);
        self.save()?;
        Ok(Some(removed))
    }
}

fn invalid_input(err: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, err)
}

/// Login-page email autofill script for an account's Muse views. Fills the
/// email field on muse.ai's login page for 12 seconds after each load and
/// stops as soon as the user types something themselves.
pub fn email_autofill_script(email: &str) -> Option<String> {
    let trimmed = email.trim();
    if trimmed.is_empty() {
        return None;
    }
    let json = serde_json::to_string(trimmed).ok()?;
    Some(format!(
        r#"(function(){{
  var EMAIL = {json};
  var host = location.hostname || '';
  if (!/(^|\.)muse\.ai$/i.test(host)) return;
  var userTyped = false;
  var deadline = Date.now() + 12000;
  function onUserInput(e) {{ if (e && e.isTrusted) userTyped = true; }}
  document.addEventListener('keydown', onUserInput, true);
  document.addEventListener('input', onUserInput, true);
  var timer = setInterval(fill, 400);
  function fill() {{
    if (userTyped || Date.now() > deadline) {{ clearInterval(timer); return; }}
    var inputs = document.querySelectorAll('input');
    for (var i = 0; i < inputs.length; i++) {{
      var el = inputs[i];
      if (el.type === 'password' || el.type === 'hidden' || el.type === 'checkbox') continue;
      var hint = ((el.getAttribute('placeholder') || '') + ' ' + (el.getAttribute('name') || '') + ' ' + (el.getAttribute('autocomplete') || '') + ' ' + (el.getAttribute('aria-label') || '')).toLowerCase();
      if (el.type === 'email' || hint.indexOf('email') >= 0 || hint.indexOf('mobile number') >= 0) {{
        if (el.value === EMAIL) {{ clearInterval(timer); return; }}
        if (el.value) continue;
        var setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
        setter.call(el, EMAIL);
        el.dispatchEvent(new Event('input', {{ bubbles: true }}));
        el.dispatchEvent(new Event('change', {{ bubbles: true }}));
        clearInterval(timer);
        return;
      }}
    }}
  }}
  fill();
}})();"#
    ))
}

/// Random UUID-v4-ish id without pulling in a crate.
pub fn new_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // Mix the clock with the address of a heap value for per-call variation.
    let marker = Box::new(0u8);
    let addr = &*marker as *const u8 as u128;
    let mixed = nanos
        .wrapping_mul(6364136223846793005)
        .wrapping_add(addr.rotate_left(17));
    let hex = format!("{mixed:032x}");
    format!(
        "{}-{}-4{}-a{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("museroom-test-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn title_prefix_is_stripped_from_stored_profile_name() {
        assert_eq!(strip_title_prefix("Chat — Wakwaw"), "Wakwaw");
        assert_eq!(strip_title_prefix("Chat – Wakwaw"), "Wakwaw");
        assert_eq!(strip_title_prefix("Chat - Wakwaw"), "Wakwaw");
        assert_eq!(strip_title_prefix("Wakwaw"), "Wakwaw");
        assert_eq!(strip_title_prefix("Chat"), "Chat");
    }

    #[test]
    fn load_heals_old_title_labels_unless_renamed() {
        let dir = temp_dir("heal-title");
        let old = r#"[{"id":"lama-1","label":"Chat — Wakwaw","partition":"muse-lama-1","lastUrl":"https://muse.ai","loggedIn":true,"profileName":"Chat — Wakwaw","nameEdited":false,"siap":true},{"id":"lama-2","label":"Chat — Wakwaw","partition":"muse-lama-2","lastUrl":"https://muse.ai","loggedIn":true,"profileName":"Chat — Wakwaw","nameEdited":true,"siap":true}]"#;
        fs::write(dir.join("accounts.json"), old).unwrap();
        let store = AccountStore::load(&dir);
        let a = store.get("lama-1").unwrap();
        assert_eq!(a.label, "Wakwaw");
        assert_eq!(a.profile_name.as_deref(), Some("Wakwaw"));
        // A manual rename stays as the user wrote it.
        let b = store.get("lama-2").unwrap();
        assert_eq!(b.label, "Chat — Wakwaw");
        assert_eq!(b.profile_name.as_deref(), Some("Wakwaw"));
    }
    #[test]
    fn create_hides_unconfirmed_account_until_ready() {
        let dir = temp_dir("accounts-unconfirmed");
        let mut store = AccountStore::load(&dir);
        let created = store.create(AccountInput::default()).unwrap();
        assert!(!created.siap);
        assert!(store.list().is_empty(), "unconfirmed account must not be listed");

        store.update(&created.id, AccountPatch { siap: Some(true), ..Default::default() }).unwrap();
        assert_eq!(store.list().len(), 1);
    }

    #[test]
    fn new_label_counts_only_visible_accounts() {
        let dir = temp_dir("label-visible");
        let mut store = AccountStore::load(&dir);
        let ready = store.create(AccountInput { siap: Some(true), ..Default::default() }).unwrap();
        assert_eq!(ready.label, "Akun 1");
        // An unconfirmed account stays hidden and does not take a number.
        let pending = store.create(AccountInput::default()).unwrap();
        assert_eq!(pending.label, "Akun 2");
        let next = store.create(AccountInput { siap: Some(true), ..Default::default() }).unwrap();
        assert_eq!(next.label, "Akun 2");
    }
    #[test]
    fn data_survives_reload() {
        let dir = temp_dir("accounts-reload");
        let mut store = AccountStore::load(&dir);
        let a = store.create(AccountInput { label: Some("Utama".into()), siap: Some(true), ..Default::default() }).unwrap();
        store.update(&a.id, AccountPatch { unread: Some(3), ..Default::default() }).unwrap();
        drop(store);

        let reloaded = AccountStore::load(&dir);
        let got = reloaded.get(&a.id).expect("account should survive reload");
        assert_eq!(got.label, "Utama");
        assert_eq!(got.unread, 3);
        assert_eq!(got.partition, format!("muse-{}", a.id));
    }

    #[test]
    fn ids_are_unique() {
        let dir = temp_dir("accounts-ids");
        let mut store = AccountStore::load(&dir);
        let a = store.create(AccountInput::default()).unwrap();
        let b = store.create(AccountInput::default()).unwrap();
        assert_ne!(a.id, b.id);
    }

    fn jpeg_data_url(size: usize) -> String {
        let mut bytes = vec![0xFFu8, 0xD8, 0xFF, 0xE0];
        bytes.resize(size, 0);
        format!("data:image/jpeg;base64,{}", crate::secrets::b64_encode(&bytes))
    }

    #[test]
    fn account_fields_default_and_validate() {
        let dir = temp_dir("account-fields");
        let mut store = AccountStore::load(&dir);
        let a = store.create(AccountInput { siap: Some(true), ..Default::default() }).unwrap();
        assert_eq!(a.avatar_color, "arang");
        assert!(a.avatar_photo.is_none());
        assert!(a.status_manual.is_none());
        assert!(!a.focal);
        assert!(a.last_opened_at.is_none());

        // Colour choices: all 8 accepted, anything else rejected.
        for color in AVATAR_COLORS {
            let updated = store
                .update(&a.id, AccountPatch { avatar_color: Some(color.into()), ..Default::default() })
                .unwrap()
                .unwrap();
            assert_eq!(updated.avatar_color, color);
        }
        assert!(store
            .update(&a.id, AccountPatch { avatar_color: Some("ungu".into()), ..Default::default() })
            .is_err());

        // Manual status: valid values + clearing.
        for status in STATUS_MANUALS {
            let updated = store
                .update(&a.id, AccountPatch { status_manual: Some(status.into()), ..Default::default() })
                .unwrap()
                .unwrap();
            assert_eq!(updated.status_manual.as_deref(), Some(status));
        }
        assert!(store
            .update(&a.id, AccountPatch { status_manual: Some("tidur".into()), ..Default::default() })
            .is_err());
        let cleared = store
            .update(&a.id, AccountPatch { status_manual: Some(String::new()), ..Default::default() })
            .unwrap()
            .unwrap();
        assert!(cleared.status_manual.is_none());
    }

    #[test]
    fn email_is_stored_trimmed_and_duplicates_blocked() {
        let dir = temp_dir("account-email");
        let mut store = AccountStore::load(&dir);
        let a = store.create(AccountInput { siap: Some(true), ..Default::default() }).unwrap();
        let b = store.create(AccountInput { siap: Some(true), ..Default::default() }).unwrap();
        let updated = store
            .update(&a.id, AccountPatch { email: Some("  Bejo@Example.com ".into()), ..Default::default() })
            .unwrap()
            .unwrap();
        assert_eq!(updated.email, "Bejo@Example.com");

        // Same address (case-insensitive) on another account is refused.
        assert!(store
            .update(&b.id, AccountPatch { email: Some("bejo@example.com".into()), ..Default::default() })
            .is_err());
        // Saving the same account again is fine, and empty clears it.
        assert!(store
            .update(&a.id, AccountPatch { email: Some("Bejo@Example.com".into()), ..Default::default() })
            .is_ok());
        let cleared = store
            .update(&a.id, AccountPatch { email: Some(String::new()), ..Default::default() })
            .unwrap()
            .unwrap();
        assert!(cleared.email.is_empty());

        // Old files without `email` load with an empty field.
        drop(store);
        let dir2 = temp_dir("account-email-old");
        fs::write(dir2.join("accounts.json"), r#"[{"id":"x","label":"X","siap":true}]"#).unwrap();
        let old = AccountStore::load(&dir2);
        assert_eq!(old.get("x").unwrap().email, "");
    }

    #[test]
    fn autofill_script_only_for_non_empty_email() {
        assert!(email_autofill_script("   ").is_none());
        let script = email_autofill_script("bejo@example.com").unwrap();
        assert!(script.contains("\"bejo@example.com\""));
        assert!(script.contains("12000"));
    }

    #[test]
    fn avatar_photo_must_be_jpeg_within_256kb() {
        let dir = temp_dir("account-photo");
        let mut store = AccountStore::load(&dir);
        let a = store.create(AccountInput { siap: Some(true), ..Default::default() }).unwrap();

        let ok = jpeg_data_url(1024);
        let updated = store
            .update(&a.id, AccountPatch { avatar_photo: Some(ok.clone()), ..Default::default() })
            .unwrap()
            .unwrap();
        assert_eq!(updated.avatar_photo.as_deref(), Some(ok.as_str()));

        // Not JPEG / not a data URL / over 256 KB are rejected, stored photo kept.
        assert!(decode_avatar_photo("data:image/png;base64,AAAA").is_err());
        assert!(decode_avatar_photo("https://x/y.jpg").is_err());
        assert!(decode_avatar_photo(&jpeg_data_url(MAX_AVATAR_PHOTO_BYTES + 1)).is_err());
        assert!(decode_avatar_photo(&jpeg_data_url(MAX_AVATAR_PHOTO_BYTES)).is_ok());
        assert!(store
            .update(&a.id, AccountPatch { avatar_photo: Some(jpeg_data_url(MAX_AVATAR_PHOTO_BYTES + 1)), ..Default::default() })
            .is_err());
        assert_eq!(store.get(&a.id).unwrap().avatar_photo.as_deref(), Some(ok.as_str()));

        // Removing works; an invalid photo in an old file is healed on load.
        store.update(&a.id, AccountPatch { avatar_photo: Some(String::new()), ..Default::default() }).unwrap();
        assert!(store.get(&a.id).unwrap().avatar_photo.is_none());
        drop(store);

        let dir2 = temp_dir("account-photo-heal");
        fs::write(
            dir2.join("accounts.json"),
            r#"[{"id":"x","label":"X","avatarColor":"ungu","avatarPhoto":"data:image/png;base64,AAAA","statusManual":"tidur","siap":true}]"#,
        )
        .unwrap();
        let healed = AccountStore::load(&dir2);
        let got = healed.get("x").unwrap();
        assert_eq!(got.avatar_color, "arang");
        assert!(got.avatar_photo.is_none());
        assert!(got.status_manual.is_none());
    }

    #[test]
    fn focal_is_exclusive_and_last_opened_is_marked() {
        let dir = temp_dir("account-focal");
        let mut store = AccountStore::load(&dir);
        let a = store.create(AccountInput { siap: Some(true), ..Default::default() }).unwrap();
        let b = store.create(AccountInput { siap: Some(true), ..Default::default() }).unwrap();
        store.update(&a.id, AccountPatch { focal: Some(true), ..Default::default() }).unwrap();
        assert!(store.get(&a.id).unwrap().focal);
        assert!(!store.get(&b.id).unwrap().focal);

        store.update(&b.id, AccountPatch { focal: Some(true), ..Default::default() }).unwrap();
        assert!(!store.get(&a.id).unwrap().focal, "only one account is monitored");
        assert!(store.get(&b.id).unwrap().focal);

        let opened = store.mark_opened(&b.id).unwrap().unwrap();
        assert!(opened.last_opened_at.as_deref().is_some_and(|t| t.ends_with('Z') && t.len() == 20));
        // Opening also counts as activity for the session monitor.
        assert_eq!(opened.last_activity_at, opened.last_opened_at);
        let active = store.note_activity(&a.id).unwrap().unwrap();
        assert!(active.last_activity_at.is_some());
        assert!(store.mark_opened("nope").unwrap().is_none());
        assert!(store.note_activity("nope").unwrap().is_none());
    }
}
