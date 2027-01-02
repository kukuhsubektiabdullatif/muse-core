//! App settings — the Rust counterpart of `settings.ts`.
//!
//! One `settings.json` in the app data directory, same shape as Electron's so
//! the file reads across both versions. The UI reads it at startup (theme,
//! language, sidebar state) and writes back on change.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Id,
    En,
}

/// A skill saved by the user from the Skill Library panel. `content` is the
/// prompt copied to the clipboard as-is.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomSkill {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub content: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// Windows toast notifications while the app is not focused.
    pub notifications_enabled: bool,
    pub theme: ThemeMode,
    /// Sidebar collapsed (the Muse views take the full width).
    pub sidebar_hidden: bool,
    pub language: Language,
    /// User-saved skills (Skill Library). Optional in old files: default empty.
    pub custom_skills: Vec<CustomSkill>,
    /// "Selalu izinkan" approval kinds, `accountId|kind` (Android parity:
    /// only the same kind of approval is auto-allowed, never everything).
    #[serde(default)]
    pub approval_always: Vec<String>,
    /// Last approval decisions from notifications (newest first, cap 100).
    #[serde(default)]
    pub approval_log: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            notifications_enabled: true,
            theme: ThemeMode::Dark,
            sidebar_hidden: false,
            // Same default as Electron. Locale sniffing ("id-ID" -> id) comes
            // with the first-run step; this keeps old files identical.
            language: Language::En,
            custom_skills: Vec::new(),
            approval_always: Vec::new(),
            approval_log: Vec::new(),
        }
    }
}

/// A partial update from the UI; `None` means "leave as is".
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub notifications_enabled: Option<bool>,
    pub theme: Option<ThemeMode>,
    pub sidebar_hidden: Option<bool>,
    pub language: Option<Language>,
    pub custom_skills: Option<Vec<CustomSkill>>,
    pub approval_always: Option<Vec<String>>,
    pub approval_log: Option<Vec<String>>,
}

pub struct SettingsStore {
    file: PathBuf,
    current: AppSettings,
}

impl SettingsStore {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("settings.json");
        let current = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<AppSettings>(&text).ok())
            .unwrap_or_default();
        Self { file, current }
    }

    pub fn get(&self) -> AppSettings {
        self.current.clone()
    }

    pub fn update(&mut self, patch: SettingsPatch) -> std::io::Result<AppSettings> {
        if let Some(v) = patch.notifications_enabled {
            self.current.notifications_enabled = v;
        }
        if let Some(v) = patch.theme {
            self.current.theme = v;
        }
        if let Some(v) = patch.sidebar_hidden {
            self.current.sidebar_hidden = v;
        }
        if let Some(v) = patch.language {
            self.current.language = v;
        }
        if let Some(v) = patch.custom_skills {
            self.current.custom_skills = v;
        }
        if let Some(v) = patch.approval_always {
            self.current.approval_always = v;
        }
        if let Some(v) = patch.approval_log {
            self.current.approval_log = v.into_iter().take(100).collect();
        }
        self.save()?;
        Ok(self.get())
    }

    fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        // Atomic write (same reason as accounts.json).
        let tmp = self.file.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(&self.current)?)?;
        fs::rename(&tmp, &self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("musecore-settings-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_then_patch_survives_reload() {
        let dir = temp_dir("reload");
        let mut store = SettingsStore::load(&dir);
        assert_eq!(store.get().theme, ThemeMode::Dark);
        assert!(!store.get().sidebar_hidden);

        store
            .update(SettingsPatch {
                theme: Some(ThemeMode::Light),
                sidebar_hidden: Some(true),
                ..Default::default()
            })
            .unwrap();
        drop(store);

        let reloaded = SettingsStore::load(&dir);
        assert_eq!(reloaded.get().theme, ThemeMode::Light);
        assert!(reloaded.get().sidebar_hidden);
        // Untouched fields keep their default.
        assert!(reloaded.get().notifications_enabled);
    }

    #[test]
    fn custom_skills_survive_reload_and_old_file_defaults_empty() {
        let dir = temp_dir("skills");
        fs::write(dir.join("settings.json"), r#"{"language":"id"}"#).unwrap();
        let mut store = SettingsStore::load(&dir);
        assert!(store.get().custom_skills.is_empty());

        let skill = CustomSkill {
            id: "s1".into(),
            name: "Riset".into(),
            desc: "Bantu riset".into(),
            content: "Baca aturan ini...".into(),
        };
        store
            .update(SettingsPatch { custom_skills: Some(vec![skill.clone()]), ..Default::default() })
            .unwrap();
        drop(store);

        let reloaded = SettingsStore::load(&dir);
        assert_eq!(reloaded.get().custom_skills, vec![skill]);
        assert_eq!(reloaded.get().language, Language::Id);
    }

    #[test]
    fn patch_without_fields_changes_nothing() {
        let dir = temp_dir("noop");
        let mut store = SettingsStore::load(&dir);
        store.update(SettingsPatch { language: Some(Language::Id), ..Default::default() }).unwrap();
        let after = store.update(SettingsPatch::default()).unwrap();
        assert_eq!(after.language, Language::Id);
    }
}
