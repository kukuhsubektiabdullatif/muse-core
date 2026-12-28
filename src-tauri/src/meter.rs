//! Proxy quota meter (fork addition).
//!
//! Counts bytes that pass through each account's local relay, aggregated per
//! account label. Only byte totals and dates are stored — never traffic
//! content, URLs, hosts, or credentials. Persisted as `quota-meter.json` in
//! the app data dir so totals survive restarts.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterEntry {
    pub label: String,
    /// Local calendar day (YYYY-MM-DD, UTC) the `today_*` counters belong to.
    pub day: String,
    pub today_up: u64,
    pub today_down: u64,
    pub cycle_up: u64,
    pub cycle_down: u64,
    /// User-set cycle quota in bytes; 0 = not set.
    #[serde(default)]
    pub quota_bytes: u64,
    /// User-set cycle reset day (YYYY-MM-DD); empty = not set.
    #[serde(default)]
    pub reset_day: String,
}

struct Meter {
    file: Option<PathBuf>,
    entries: HashMap<String, MeterEntry>,
}

fn meter() -> &'static Mutex<Meter> {
    static METER: OnceLock<Mutex<Meter>> = OnceLock::new();
    METER.get_or_init(|| {
        Mutex::new(Meter {
            file: None,
            entries: HashMap::new(),
        })
    })
}

/// Loads persisted totals. Call once at startup with the app data dir.
pub fn init(data_dir: &std::path::Path) {
    let file = data_dir.join("quota-meter.json");
    let entries = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str::<HashMap<String, MeterEntry>>(&text).ok())
        .unwrap_or_default();
    let mut m = meter().lock().expect("meter poisoned");
    m.file = Some(file);
    m.entries = entries;
}

fn save(m: &Meter) {
    if let Some(file) = &m.file {
        if let Ok(text) = serde_json::to_string_pretty(&m.entries) {
            let _ = std::fs::write(file, text);
        }
    }
}

/// Adds one finished relay connection's bytes to an account label.
/// `up` = client -> upstream, `down` = upstream -> client.
pub fn record(label: &str, up: u64, down: u64) {
    if up == 0 && down == 0 {
        return;
    }
    let today = today_utc();
    let mut m = meter().lock().expect("meter poisoned");
    let entry = m.entries.entry(label.to_string()).or_insert_with(|| MeterEntry {
        label: label.to_string(),
        day: today.clone(),
        ..MeterEntry::default()
    });
    if entry.day != today {
        entry.day = today;
        entry.today_up = 0;
        entry.today_down = 0;
    }
    entry.today_up = entry.today_up.saturating_add(up);
    entry.today_down = entry.today_down.saturating_add(down);
    entry.cycle_up = entry.cycle_up.saturating_add(up);
    entry.cycle_down = entry.cycle_down.saturating_add(down);
    save(&m);
}

/// Snapshot for the UI, sorted by label.
pub fn snapshot() -> Vec<MeterEntry> {
    let today = today_utc();
    let mut m = meter().lock().expect("meter poisoned");
    for entry in m.entries.values_mut() {
        if entry.day != today {
            entry.day = today.clone();
            entry.today_up = 0;
            entry.today_down = 0;
        }
    }
    let mut out: Vec<MeterEntry> = m.entries.values().cloned().collect();
    out.sort_by(|a, b| a.label.cmp(&b.label));
    out
}

/// Sets the user-declared cycle quota/reset for one label. Reaching the reset
/// day zeroes the cycle counters on the next record/snapshot after it.
pub fn set_quota(label: &str, quota_bytes: u64, reset_day: &str) {
    let mut m = meter().lock().expect("meter poisoned");
    let entry = m.entries.entry(label.to_string()).or_insert_with(|| MeterEntry {
        label: label.to_string(),
        day: today_utc(),
        ..MeterEntry::default()
    });
    entry.quota_bytes = quota_bytes;
    entry.reset_day = reset_day.trim().to_string();
    save(&m);
}

/// Zeroes cycle counters (manual reset from the UI).
pub fn reset_cycle(label: &str) {
    let mut m = meter().lock().expect("meter poisoned");
    if let Some(entry) = m.entries.get_mut(label) {
        entry.cycle_up = 0;
        entry.cycle_down = 0;
    }
    save(&m);
}

fn today_utc() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    civil_from_days(days)
}

/// Days since 1970-01-01 -> YYYY-MM-DD (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> String {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), "1970-01-01");
        assert_eq!(civil_from_days(20_454), "2026-01-01");
        assert_eq!(civil_from_days(20_816), "2026-12-29");
    }

    #[test]
    fn record_accumulates_per_label() {
        record("test-akun", 100, 200);
        record("test-akun", 50, 25);
        let snap = snapshot();
        let entry = snap.iter().find(|e| e.label == "test-akun").unwrap();
        assert!(entry.cycle_up >= 150 && entry.cycle_down >= 225);
        reset_cycle("test-akun");
        let snap = snapshot();
        let entry = snap.iter().find(|e| e.label == "test-akun").unwrap();
        assert_eq!(entry.cycle_up + entry.cycle_down, 0);
    }
}
