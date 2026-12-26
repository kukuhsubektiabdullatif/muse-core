//! Hidden monitor tabs — Rust counterpart of Electron's `monitor.ts`.
//!
//! Keeps every logged-in account's Muse page loaded in a hidden child view so
//! new replies are detected while the account is not open in a tab (and not
//! asleep). Each monitor view uses the account's own profile folder (same
//! login cookies as its tabs) and the account's relay arguments, sits parked
//! off-screen, and is re-navigated every 5 minutes so Muse keeps its live
//! connection. Only accounts that are logged in, awake and not open in a tab
//! are monitored.

use crate::accounts::Account;
use crate::tabs::{spawn_extra_view, ExtraViewSpec};
use crate::windows::AccountWindows;
use crate::Accounts;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Re-navigate hidden tabs periodically so Muse keeps receiving replies.
const RELOAD_MS: u64 = 5 * 60 * 1000;
/// Space out starting many hidden tabs so the first paint is not a burst.
const SPAWN_STAGGER_MS: u64 = 4000;

struct Entry {
    /// Access token for the reload loop; setting it stops the loop.
    stop: Arc<AtomicBool>,
}


#[derive(Clone, Default)]
pub struct Monitor {
    entries: Arc<Mutex<HashMap<String, Entry>>>,
    /// Accounts waiting in the staggered spawn queue.
    pending: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl Monitor {
    /// Brings the set of hidden tabs in line with the current account list
    /// (Electron `AccountMonitor.start`).
    pub fn start(&self, app: &AppHandle) {
        // "Wajib lewat VPS": an account bound to an offline VPS profile (while
        // `required` is on) keeps no hidden Muse view - it would load through
        // the pool relay/direct route. Others keep monitoring.
        let Some(store) = app.try_state::<Accounts>() else {
            return;
        };
        let accounts: Vec<Account> = store
            .0
            .lock()
            .expect("account store poisoned")
            .list()
            .into_iter()
            .cloned()
            .collect();
        let open_in_tab: Vec<String> = app
            .try_state::<crate::tabs::Tabs>()
            .map(|tabs| {
                tabs.ids()
                    .into_iter()
                    .filter_map(|id| tabs.tab_info(&id).map(|(acc, _)| acc))
                    .collect()
            })
            .unwrap_or_default();
        let wanted: Vec<Account> = accounts
            .into_iter()
            .filter(|a| {
                a.logged_in
                    && !a.asleep
                    && !open_in_tab.iter().any(|id| id == &a.id)
                    && !crate::route::is_blocked(app, &a.id)
            })
            .collect();

        // Stop monitoring accounts that are gone, logged out, asleep, or now
        // open in a tab.
        let stale: Vec<String> = {
            let entries = self.entries.lock().expect("monitor entries poisoned");
            entries
                .keys()
                .filter(|id| !wanted.iter().any(|a| &a.id == *id))
                .cloned()
                .collect()
        };
        for id in stale {
            self.stop_account(app, &id);
        }
        // Cancel pending spawns that are no longer wanted.
        {
            let mut pending = self.pending.lock().expect("monitor pending poisoned");
            let stale: Vec<String> = pending
                .keys()
                .filter(|id| !wanted.iter().any(|a| &a.id == *id))
                .cloned()
                .collect();
            for id in stale {
                if let Some(stop) = pending.remove(&id) {
                    stop.store(true, Ordering::SeqCst);
                }
            }
        }
        // Start newly eligible accounts, staggered to avoid a burst.
        let mut to_spawn: Vec<Account> = Vec::new();
        {
            let entries = self.entries.lock().expect("monitor entries poisoned");
            let mut pending = self.pending.lock().expect("monitor pending poisoned");
            for account in wanted {
                if entries.contains_key(&account.id) || pending.contains_key(&account.id) {
                    continue;
                }
                let stop = Arc::new(AtomicBool::new(false));
                pending.insert(account.id.clone(), stop.clone());
                to_spawn.push(account);
            }
        }
        for (index, account) in to_spawn.into_iter().enumerate() {
            let monitor = self.clone();
            let app = app.clone();
            let stop = self
                .pending
                .lock()
                .expect("monitor pending poisoned")
                .get(&account.id)
                .cloned()
                .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(SPAWN_STAGGER_MS * index as u64)).await;
                monitor
                    .pending
                    .lock()
                    .expect("monitor pending poisoned")
                    .remove(&account.id);
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                if !monitor.is_wanted(&app, &account.id) {
                    return;
                }
                monitor.spawn(&app, account);
            });
        }
    }

    /// Is this account still logged in, awake and not open in a tab?
    fn is_wanted(&self, app: &AppHandle, account_id: &str) -> bool {
        if crate::route::is_blocked(app, account_id) {
            return false;
        }
        let Some(store) = app.try_state::<Accounts>() else {
            return false;
        };
        let Some(account) = store.0.lock().expect("account store poisoned").get(account_id).cloned() else {
            return false;
        };
        if !account.logged_in || account.asleep {
            return false;
        }
        let open_in_tab = app
            .try_state::<crate::tabs::Tabs>()
            .is_some_and(|tabs| tabs.tab_for(account_id).is_some());
        !open_in_tab
    }

    /// Stops one account's hidden monitor view right away (account deleted,
    /// asleep, logged out or opened in a tab): drops the entry, cancels a
    /// pending staggered spawn, forgets its notifications, closes its view
    /// (which shares the account's profile folder) and frees its relay.
    pub fn stop_account(&self, app: &AppHandle, account_id: &str) {
        self.remove_entry(account_id);
        let pending = self.pending.lock().expect("monitor pending poisoned").remove(account_id);
        if let Some(stop) = pending {
            stop.store(true, Ordering::SeqCst);
        }
        crate::notifications::forget_view(&format!("monitor-{account_id}"));
        if let Some(view) = app.get_webview(&format!("monitor-{account_id}")) {
            let _ = view.close();
        }
        if let Some(windows) = app.try_state::<AccountWindows>() {
            windows.stop_relay_if_idle(app, account_id);
        }
    }

    /// Stops an account's hidden view and waits until it is really gone
    /// (deleting the account wipes its profile folder right after).
    pub async fn stop_account_and_wait(&self, app: &AppHandle, account_id: &str) {
        self.stop_account(app, account_id);
        let label = format!("monitor-{account_id}");
        for _ in 0..60 {
            if app.get_webview(&label).is_none() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }

    /// Stops and waits for the hidden monitor views of every account bound to
    /// a VPS profile. Called before reconnecting that profile's tunnel so the
    /// route change never races the monitor for the account's profile folder.
    pub async fn stop_monitors_for_vps(app: &AppHandle, profile_id: &str) {
        let account_ids: Vec<String> = app
            .try_state::<Accounts>()
            .map(|accounts| {
                let store = accounts.0.lock().expect("account store poisoned");
                store
                    .list()
                    .into_iter()
                    .filter(|a| a.vps_id.as_deref() == Some(profile_id))
                    .map(|a| a.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        if let Some(monitor) = app.try_state::<Monitor>() {
            let monitor = monitor.inner().clone();
            for account_id in &account_ids {
                monitor.stop_account_and_wait(app, account_id).await;
            }
        }
    }

    /// Reconnects every VPS profile bound to an account when the
    /// "Sambungkan otomatis" switch is on. Called when the app starts and
    /// when its window is reopened from the tray. Profiles already online or
    /// connecting are left alone; failures are logged for diagnostics.
    pub async fn auto_connect_vps(app: &AppHandle) {
        let Some(vps) = app.try_state::<crate::Vps>() else {
            return;
        };
        // "Sambungkan otomatis" is persisted in `vps.json`; default off.
        let targets: Vec<String> = {
            let store = vps.0.lock().expect("vps store poisoned");
            if !store.auto_connect() {
                return;
            }
            store
                .view()
                .profiles
                .into_iter()
                .filter(|p| !p.dipakai_oleh.is_empty() || p.lock_at.is_some())
                .map(|p| p.id)
                .collect()
        };
        for profile_id in targets {
            let status = app
                .try_state::<crate::tunnel::Tunnel>()
                .map(|t| t.0.status_of(&profile_id))
                .unwrap_or_else(|| crate::tunnel::TunnelStatus::off(&profile_id));
            if matches!(
                status.state,
                crate::tunnel::State::Online | crate::tunnel::State::Connecting
            ) {
                continue;
            }
            let Some(tunnel) = app.try_state::<crate::tunnel::Tunnel>() else {
                return;
            };
            let runner = tunnel.0.get_or_create(&profile_id);
            runner.note_connect_intent(true);
            let handle = app.clone();
            let id = profile_id.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::tunnel::connect_auto(&handle, &id).await;
            });
        }
    }

    /// Drops one entry (its reload loop stops through the shared flag).
    fn remove_entry(&self, account_id: &str) {
        if let Some(entry) = self.entries.lock().expect("monitor entries poisoned").remove(account_id) {
            entry.stop.store(true, Ordering::SeqCst);
        }
    }

    fn spawn(&self, app: &AppHandle, account: Account) {
        let label = format!("monitor-{}", account.id);
        if app.get_webview(&label).is_some() {
            return;
        }
        let Some(windows) = app.try_state::<AccountWindows>() else {
            return;
        };
        let upstream = account.proxy_id.as_deref().and_then(|pid| {
            let proxies = app.try_state::<crate::Proxies>()?;
            let pool = proxies.0.lock().expect("proxy store poisoned");
            pool.upstream(pid)
        });
        let data_dir = windows.profile_dir(&account.partition);
        let account_partition = account.partition.clone();
        let url = if account.last_url.trim().is_empty() {
            "https://muse.ai".to_string()
        } else {
            account.last_url.clone()
        };
        let app_for_args = app.clone();
        let account_id = account.id.clone();
        let label_clone = label.clone();
        // Register the entry before creating the view so `stop_account` (delete
        // / sleep) cancels a spawn that is still waiting for its relay args.
        let stop = Arc::new(AtomicBool::new(false));
        self.entries
            .lock()
            .expect("monitor entries poisoned")
            .insert(account_id.clone(), Entry { stop: stop.clone() });
        let monitor = self.clone();
        tauri::async_runtime::spawn(async move {
            let Some(windows) = app_for_args.try_state::<AccountWindows>() else {
                monitor.remove_entry(&account_id);
                return;
            };
            let args = match windows.view_args(&app_for_args, &account_id, upstream).await {
                Ok(args) => args,
                Err(err) => {
                    eprintln!("[musecore] monitor relay: {err}");
                    monitor.remove_entry(&account_id);
                    return;
                }
            };
            if stop.load(Ordering::SeqCst) || !monitor.is_wanted(&app_for_args, &account_id) {
                monitor.remove_entry(&account_id);
                return;
            }
            // The view uses the account's profile folder: wait until the
            // previous WebView2 on it (closed monitor/tab) really let go, or
            // the creation fails with ERROR_INVALID_STATE.
            if let Some(windows) = app_for_args.try_state::<AccountWindows>() {
                let _ = windows.wait_profile_released(&account_partition, 8000).await;
            }
            if stop.load(Ordering::SeqCst) || !monitor.is_wanted(&app_for_args, &account_id) {
                monitor.remove_entry(&account_id);
                return;
            }
            let spec = ExtraViewSpec {
                label: label_clone.clone(),
                url,
                data_dir,
                args,
                account_id: Some(account_id.clone()),
            };
            spawn_extra_view(&app_for_args, spec);
            // Creation is async: if the view never appears (failed), drop the
            // entry and retry once later so the account is not left unmonitored.
            {
                let check_app = app_for_args.clone();
                let check_label = label_clone.clone();
                let check_monitor = monitor.clone();
                let check_id = account_id.clone();
                let check_stop = stop.clone();
                tauri::async_runtime::spawn(async move {
                    for _ in 0..20 {
                        tokio::time::sleep(Duration::from_millis(250)).await;
                        if check_stop.load(Ordering::SeqCst) {
                            return;
                        }
                        if check_app.get_webview(&check_label).is_some() {
                            return;
                        }
                    }
                    if check_stop.load(Ordering::SeqCst) {
                        return;
                    }
                    check_monitor.remove_entry(&check_id);
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                    if !check_stop.load(Ordering::SeqCst) && check_monitor.is_wanted(&check_app, &check_id) {
                        check_monitor.start(&check_app);
                    }
                });
            }
            crate::notifications::watch_muse_messages(&app_for_args, &label_clone, &account_id);
            // Periodic re-navigation so the hidden tab keeps receiving replies.
            let app_reload = app_for_args.clone();
            let label_reload = label_clone.clone();
            let id_reload = account_id.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(RELOAD_MS)).await;
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    if app_reload.try_state::<Monitor>().is_none() {
                        break;
                    }
                    let Some(view) = app_reload.get_webview(&label_reload) else {
                        break;
                    };
                    if let Ok(url) = "https://muse.ai".parse() {
                        let _ = view.navigate(url);
                    }
                    let _ = &id_reload;
                }
            });
        });
    }

    /// Reloads one account's hidden tab (its proxy was just changed).
    pub fn reload_account(&self, app: &AppHandle, account_id: &str) {
        let label = format!("monitor-{account_id}");
        let Some(view) = app.get_webview(&label) else {
            return;
        };
        if let Ok(url) = "https://muse.ai".parse() {
            let _ = view.navigate(url);
        }
    }

    /// Ids of accounts that currently have a hidden background monitor tab
    /// running (for the session monitor screen).
    pub fn active_ids(&self) -> Vec<String> {
        let entries = self.entries.lock().expect("monitor entries poisoned");
        let pending = self.pending.lock().expect("monitor pending poisoned");
        let mut ids: Vec<String> = entries
            .keys()
            .chain(pending.keys())
            .cloned()
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// Stops every hidden tab (window closed / app quitting).
    pub fn destroy_all(&self, app: &AppHandle) {
        let mut entries = self.entries.lock().expect("monitor entries poisoned");
        for (id, entry) in entries.drain() {
            entry.stop.store(true, Ordering::SeqCst);
            crate::notifications::forget_view(&format!("monitor-{id}"));
            if let Some(view) = app.get_webview(&format!("monitor-{id}")) {
                let _ = view.close();
            }
        }
        let mut pending = self.pending.lock().expect("monitor pending poisoned");
        for (_, stop) in pending.drain() {
            stop.store(true, Ordering::SeqCst);
        }
    }
}
