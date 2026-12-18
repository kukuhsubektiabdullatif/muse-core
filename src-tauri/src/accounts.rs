//! Account persistence — the Rust counterpart of the Electron `AccountStore`.
//!
//! One JSON file (`accounts.json`) inside the app data directory. Every account
//! keeps its own "session" directory (WebView2 user-data folder) instead of an
//! Electron `persist:` partition; that is what isolates logins.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MUSE_URL: &str = "https://muse.ai";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Account {
    pub id: String,
    pub label: String,
    /// Avatar as a data URL, captured from the logged-in Muse account.
    pub avatar: Option<String>,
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
    /// `false` while the add-account popup is still open: not listed, no tab.
    pub siap: bool,
}

impl Default for Account {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            avatar: None,
            partition: String::new(),
            last_url: MUSE_URL.to_string(),
            logged_in: false,
            profile_name: None,
            name_edited: false,
            unread: 0,
            asleep: false,
            proxy_id: None,
            siap: true,
        }
    }
}

impl Account {
    /// Fields that were never stored get safe defaults (old files, new fields).
    fn backfill(&mut self) {
        if self.id.is_empty() {
            self.id = new_id();
        }
        if self.partition.is_empty() {
            self.partition = format!("muse-{}", self.id);
        }
        if self.last_url.is_empty() {
            self.last_url = MUSE_URL.to_string();
        }
        if self.label.is_empty() {
            self.label = format!("Akun {}", &self.id[..4.min(self.id.len())]);
        }
    }
}

/// Fields the UI is allowed to change. `None` means "leave as is".
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountPatch {
    pub label: Option<String>,
    pub avatar: Option<Option<String>>,
    pub last_url: Option<String>,
    pub logged_in: Option<bool>,
    pub profile_name: Option<Option<String>>,
    pub name_edited: Option<bool>,
    pub unread: Option<i32>,
    pub asleep: Option<bool>,
    pub proxy_id: Option<Option<String>>,
    pub siap: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountInput {
    pub label: Option<String>,
    pub avatar: Option<String>,
    /// Defaults to `false`: a new account waits for the connection popup.
    pub siap: Option<bool>,
}

pub struct AccountStore {
    file: PathBuf,
    accounts: Vec<Account>,
}

impl AccountStore {
    /// Loads `accounts.json`, tolerating a missing or broken file (starts empty).
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("accounts.json");
        let accounts = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<Account>>(&text).ok())
            // Old records may miss newer fields; `default` above fills them in.
            .map(|mut list| {
                for account in &mut list {
                    account.backfill();
                }
                list
            })
            .unwrap_or_default();
        Self { file, accounts }
    }

    fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(&self.accounts)?;
        fs::write(&self.file, text)
    }

    /// Accounts the UI may show: still-unconfirmed ones are hidden.
    pub fn list(&self) -> Vec<&Account> {
        self.accounts.iter().filter(|a| a.siap).collect()
    }

    pub fn get(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    /// Every stored account, including ones still waiting on the popup.
    pub fn all(&self) -> &[Account] {
        &self.accounts
    }

    pub fn create(&mut self, input: AccountInput) -> std::io::Result<Account> {
        let id = new_id();
        let label = match input.label.map(|l| l.trim().to_string()) {
            Some(l) if !l.is_empty() => l,
            _ => format!("Akun {}", self.accounts.len() + 1),
        };
        let account = Account {
            partition: format!("muse-{}", id),
            label,
            avatar: input.avatar,
            id,
            siap: input.siap.unwrap_or(false),
            ..Account::default()
        };
        self.accounts.push(account.clone());
        self.save()?;
        Ok(account)
    }

    pub fn update(&mut self, id: &str, patch: AccountPatch) -> std::io::Result<Option<Account>> {
        let Some(account) = self.accounts.iter_mut().find(|a| a.id == id) else {
            return Ok(None);
        };
        if let Some(label) = patch.label {
            let trimmed = label.trim();
            if !trimmed.is_empty() {
                account.label = trimmed.to_string();
            }
        }
        if let Some(avatar) = patch.avatar {
            account.avatar = avatar;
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
        if let Some(v) = patch.siap {
            account.siap = v;
        }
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
        let dir = std::env::temp_dir().join(format!("musecore-test-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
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
}
