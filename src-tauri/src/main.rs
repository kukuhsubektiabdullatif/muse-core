//! Musecore — Tauri + Rust.
//!
//! Features are ported one at a time from the Electron version (`muse-core-bak`).
//! Done so far:
//!   1. account persistence (`accounts.json`)
//!   2. one Muse window per account, with its own WebView2 profile folder
//!   3. proxy pool (`pool.json`) connected to accounts
//!   3.5 React UI (`ui/`), pool panel, connection popups, settings
//!
//! Not ported yet: tabs / split view inside the main window (step 7), account
//! sleep, notifications, tray, auto-update. The UI shows those as unavailable.
//!
//! Experiment mode (optional, needs the environment variables):
//!   MUSE_PROXY_KIND=socks5|http, MUSE_PROXY_HOST, MUSE_PROXY_PORT,
//!   MUSE_PROXY_USER, MUSE_PROXY_PASS, MUSE_CHECK_URL
//! When those are set, an extra window opens through the local relay to prove
//! proxy routing still works.

mod accounts;
mod proxies;
mod proxy;
mod relay;
mod settings;
mod windows;

use accounts::{Account, AccountInput, AccountPatch, AccountStore};
use proxies::{ProxyPatch, ProxyStore, ProxyView};
use settings::{AppSettings, SettingsPatch, SettingsStore};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use windows::{AccountWindows, WindowSpec};

/// Account list + mutations, shared across IPC calls.
struct Accounts(Mutex<AccountStore>);

/// Proxy pool, shared across IPC calls.
struct Proxies(Mutex<ProxyStore>);

/// App settings (theme, language, sidebar), shared across IPC calls.
struct Settings(Mutex<SettingsStore>);

/// Entries being probed right now (drives the pool's probing state).
#[derive(Default)]
struct ProbeState {
    running: Mutex<std::collections::HashSet<String>>,
}

// ---------------------------------------------------------------------------
// Accounts
// ---------------------------------------------------------------------------

#[tauri::command]
fn accounts_list(accounts: State<'_, Accounts>) -> Vec<Account> {
    accounts
        .0
        .lock()
        .expect("account store poisoned")
        .list()
        .into_iter()
        .cloned()
        .collect()
}

#[tauri::command]
fn accounts_add(accounts: State<'_, Accounts>, input: Option<AccountInput>) -> Result<Account, String> {
    accounts
        .0
        .lock()
        .expect("account store poisoned")
        .create(input.unwrap_or_default())
        .map_err(|e| e.to_string())
}

/// Updates an account. A label change from the UI is a manual rename, so it
/// stops the profile name from overwriting it later (same rule as Electron).
#[tauri::command]
fn accounts_update(accounts: State<'_, Accounts>, id: String, patch: AccountPatch) -> Result<Option<Account>, String> {
    let mut patch = patch;
    if patch.label.is_some() {
        patch.name_edited = Some(true);
    }
    accounts
        .0
        .lock()
        .expect("account store poisoned")
        .update(&id, patch)
        .map_err(|e| e.to_string())
}

/// Deletes an account without leaving a trace.
///
/// Order matters: windows are closed and their profile released *before* the
/// record is removed (so a closing WebView2 does not recreate the folder), and
/// the folder is deleted only after WebView2 let go of it.
#[tauri::command]
async fn accounts_remove(app: AppHandle, id: String) -> Result<(), String> {
    let account = {
        let accounts = app.state::<Accounts>();
        let found = accounts.0.lock().expect("account store poisoned").get(&id).cloned();
        found
    };
    let Some(account) = account else {
        return Ok(());
    };

    close_account_windows(&app, &id).await;
    let windows = app.state::<AccountWindows>();
    windows.wait_profile_released(&account.partition, 5000).await;

    {
        let accounts = app.state::<Accounts>();
        accounts
            .0
            .lock()
            .expect("account store poisoned")
            .remove(&id)
            .map_err(|e| e.to_string())?;
    }
    {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        pool.release_account(&id).map_err(|e| e.to_string())?;
        for view in pool.list_view() {
            let _ = app.emit("pool:entry-changed", view);
        }
    }

    if windows::wipe_profile(windows.sessions_dir(), &account.partition).is_err() {
        // A handle may still linger for a moment; give it a little longer
        // before reporting the folder as left behind.
        windows.wait_profile_released(&account.partition, 3000).await;
        if windows::wipe_profile(windows.sessions_dir(), &account.partition).is_err() {
            eprintln!("[musecore] profil akun tidak bisa dihapus: {}", account.partition);
        }
    }
    Ok(())
}

/// Closes every Muse window of an account. The relay of its last window stops
/// inside `forget`.
async fn close_account_windows(app: &AppHandle, id: &str) -> usize {
    let windows = app.state::<AccountWindows>();
    let labels = windows.open_labels(id);
    let mut closed = 0;
    for label in labels {
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.close();
            closed += 1;
        }
        windows.forget(&label);
    }
    closed
}

/// Opens (or focuses) the Muse window of one account.
///
/// The window uses the account's own profile folder, so logins are isolated,
/// and it exits through the account's proxy when one is set.
/// A second call while it is open just brings the existing window forward.
#[tauri::command]
async fn accounts_open(app: AppHandle, id: String) -> Result<String, String> {
    let account = {
        let accounts = app.state::<Accounts>();
        let found = accounts.0.lock().expect("account store poisoned").get(&id).cloned();
        found
    };
    let Some(account) = account else {
        return Err("akun tidak ditemukan".into());
    };

    // Focus an already-open window instead of opening a duplicate.
    let windows = app.state::<AccountWindows>();
    for label in windows.open_labels(&account.id) {
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.set_focus();
            return Ok(label);
        }
    }

    // The account's proxy, if it holds one; otherwise connect directly.
    let upstream = account.proxy_id.as_deref().and_then(|proxy_id| {
        let proxies = app.state::<Proxies>();
        let pool = proxies.0.lock().expect("proxy store poisoned");
        pool.upstream(proxy_id)
    });

    let spec = WindowSpec {
        account_id: account.id.clone(),
        label: account.label.clone(),
        url: account.last_url.clone(),
        partition: account.partition.clone(),
        upstream,
        data_dir: None,
    };
    windows.open(&app, spec).await
}

/// Labels of the Muse windows currently open for an account.
#[tauri::command]
fn accounts_open_windows(app: AppHandle, id: String) -> Vec<String> {
    let windows = app.state::<AccountWindows>();
    let mut labels = windows.open_labels(&id);
    labels.retain(|label| app.get_webview_window(label).is_some());
    labels
}

/// Closes every Muse window of an account and stops their relays.
#[tauri::command]
async fn accounts_close(app: AppHandle, id: String) -> Result<usize, String> {
    Ok(close_account_windows(&app, &id).await)
}

/// Result of the connection popup: `{ ok: true, entry? }` or
/// `{ ok: false, reason: "missing" | "held" }`.
///
/// With a proxy, the account becomes visible *held* by that entry (and locked
/// to it when `lock`); without one, it becomes visible on the direct connection.
#[tauri::command]
async fn accounts_connect(
    app: AppHandle,
    id: String,
    proxy_id: Option<String>,
    lock: bool,
) -> Result<serde_json::Value, String> {
    {
        let accounts = app.state::<Accounts>();
        let exists = accounts.0.lock().expect("account store poisoned").get(&id).is_some();
        if !exists {
            return Ok(serde_json::json!({ "ok": false, "reason": "missing" }));
        }
    }

    if let Some(proxy) = proxy_id.as_deref() {
        let (view, free) = {
            let proxies = app.state::<Proxies>();
            let mut pool = proxies.0.lock().expect("proxy store poisoned");
            let free = pool.available_for(proxy, &id);
            if free {
                pool.assign(proxy, &id, lock).map_err(|e| e.to_string())?;
            }
            (pool.view(proxy), free)
        };
        if view.is_none() {
            return Ok(serde_json::json!({ "ok": false, "reason": "missing" }));
        }
        if !free {
            return Ok(serde_json::json!({ "ok": false, "reason": "held" }));
        }
        let account = {
            let accounts = app.state::<Accounts>();
            accounts
                .0
                .lock()
                .expect("account store poisoned")
                .update(
                    &id,
                    AccountPatch { proxy_id: Some(Some(proxy.to_string())), siap: Some(true), ..Default::default() },
                )
                .map_err(|e| e.to_string())?;
            let found = accounts.0.lock().expect("account store poisoned").get(&id).cloned();
            found
        };
        for view in app.state::<Proxies>().0.lock().expect("proxy store poisoned").list_view() {
            let _ = app.emit("pool:entry-changed", view);
        }
        return Ok(serde_json::json!({ "ok": true, "account": account }));
    }
    {
        let proxies = app.state::<Proxies>();
        proxies
            .0
            .lock()
            .expect("proxy store poisoned")
            .release_account(&id)
            .map_err(|e| e.to_string())?;
    }
    let account = {
        let accounts = app.state::<Accounts>();
        accounts
            .0
            .lock()
            .expect("account store poisoned")
            .update(&id, AccountPatch { proxy_id: Some(None), siap: Some(true), ..Default::default() })
            .map_err(|e| e.to_string())?;
        let found = accounts.0.lock().expect("account store poisoned").get(&id).cloned();
        found
    };
    Ok(serde_json::json!({ "ok": true, "account": account }))
}

/// Connection popup closed without a choice: the unconfirmed account is
/// dropped before it ever connected (no window, no data to clean).
#[tauri::command]
async fn accounts_cancel(app: AppHandle, id: String) -> Result<(), String> {
    let account = {
        let accounts = app.state::<Accounts>();
        let found = accounts.0.lock().expect("account store poisoned").get(&id).cloned();
        found
    };
    let Some(account) = account else {
        return Ok(());
    };
    if account.siap {
        // A confirmed account is never cancelled from the popup.
        return Ok(());
    }
    close_account_windows(&app, &id).await;
    {
        let accounts = app.state::<Accounts>();
        accounts
            .0
            .lock()
            .expect("account store poisoned")
            .remove(&id)
            .map_err(|e| e.to_string())?;
    }
    let windows = app.state::<AccountWindows>();
    windows.wait_profile_released(&account.partition, 3000).await;
    let _ = windows::wipe_profile(windows.sessions_dir(), &account.partition);
    Ok(())
}

/// Connects an account through a proxy (or `None` for a direct connection).
///
/// Changing the route reopens the account's windows so the new network path is
/// used; the profile folder stays the same, so logins are untouched.
#[tauri::command]
async fn accounts_set_proxy(app: AppHandle, id: String, proxy_id: Option<String>) -> Result<String, String> {
    {
        let accounts = app.state::<Accounts>();
        let mut store = accounts.0.lock().expect("account store poisoned");
        if let Some(proxy) = proxy_id.as_deref() {
            let proxies = app.state::<Proxies>();
            let pool = proxies.0.lock().expect("proxy store poisoned");
            if pool.get(proxy).is_none() {
                return Err("proxy tidak ditemukan".into());
            }
        }
        store
            .update(&id, AccountPatch { proxy_id: Some(proxy_id.clone()), ..Default::default() })
            .map_err(|e| e.to_string())?
            .ok_or("akun tidak ditemukan")?;
    }

    {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        pool.release_account(&id).map_err(|e| e.to_string())?;
        if let Some(proxy) = proxy_id.as_deref() {
            pool.assign(proxy, &id, false).map_err(|e| e.to_string())?;
        }
        for view in pool.list_view() {
            let _ = app.emit("pool:entry-changed", view);
        }
    }
    Ok(reopen_on_new_route(&app, &id).await?.unwrap_or_default())
}

/// Header "Change IP": switches an existing account's proxy.
/// Returns `{ ok: true }` or `{ ok: false, reason }`.
///
/// The new proxy must answer before it is kept: a failed measurement rolls the
/// account back to the entry it had, so it never ends up without a route.
#[tauri::command]
async fn accounts_change_proxy(
    app: AppHandle,
    id: String,
    proxy_id: Option<String>,
    lock: bool,
) -> Result<serde_json::Value, String> {
    let previous = {
        let accounts = app.state::<Accounts>();
        let store = accounts.0.lock().expect("account store poisoned");
        let Some(account) = store.get(&id) else {
            return Ok(serde_json::json!({ "ok": false, "reason": "missing" }));
        };
        if !account.siap {
            return Ok(serde_json::json!({ "ok": false, "reason": "unready" }));
        }
        account.proxy_id.clone()
    };

    // Same entry: only the lock choice changes.
    if previous == proxy_id {
        if let Some(proxy) = proxy_id.as_deref() {
            let proxies = app.state::<Proxies>();
            let mut pool = proxies.0.lock().expect("proxy store poisoned");
            pool.assign(proxy, &id, lock).map_err(|e| e.to_string())?;
            for view in pool.list_view() {
                let _ = app.emit("pool:entry-changed", view);
            }
        }
        let account = {
            let accounts = app.state::<Accounts>();
            let store = accounts.0.lock().expect("account store poisoned");
            store.get(&id).cloned()
        };
        return Ok(serde_json::json!({ "ok": true, "account": account }));
    }

    if let Some(proxy) = proxy_id.as_deref() {
        let (free, exists) = {
            let proxies = app.state::<Proxies>();
            let mut pool = proxies.0.lock().expect("proxy store poisoned");
            let exists = pool.get(proxy).is_some();
            let free = exists && pool.available_for(proxy, &id);
            if free {
                pool.assign(proxy, &id, lock).map_err(|e| e.to_string())?;
            }
            (free, exists)
        };
        if !exists {
            return Ok(serde_json::json!({ "ok": false, "reason": "missing-proxy" }));
        }
        if !free {
            return Ok(serde_json::json!({ "ok": false, "reason": "held" }));
        }
    }
    {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        pool.release_account_except(&id, proxy_id.as_deref());
        for view in pool.list_view() {
            let _ = app.emit("pool:entry-changed", view);
        }
    }
    {
        let accounts = app.state::<Accounts>();
        accounts
            .0
            .lock()
            .expect("account store poisoned")
            .update(&id, AccountPatch { proxy_id: Some(proxy_id.clone()), ..Default::default() })
            .map_err(|e| e.to_string())?;
    }

    if let Some(proxy) = proxy_id.as_deref() {
        let upstream = {
            let proxies = app.state::<Proxies>();
            let pool = proxies.0.lock().expect("proxy store poisoned");
            pool.upstream(proxy)
        };
        let reachable = match upstream {
            Some(upstream) => proxies::probe(&upstream).await.is_ok(),
            None => false,
        };
        if !reachable {
            // Roll back to the entry the account had.
            {
                let proxies = app.state::<Proxies>();
                let mut pool = proxies.0.lock().expect("proxy store poisoned");
                pool.release_account_except(&id, previous.as_deref());
                if let Some(previous) = previous.as_deref() {
                    let _ = pool.assign(previous, &id, false);
                }
                for view in pool.list_view() {
                    let _ = app.emit("pool:entry-changed", view);
                }
            }
            let accounts = app.state::<Accounts>();
            let _ = accounts
                .0
                .lock()
                .expect("account store poisoned")
                .update(&id, AccountPatch { proxy_id: Some(previous), ..Default::default() });
            return Ok(serde_json::json!({ "ok": false, "reason": "unreachable" }));
        }
    }

    reopen_on_new_route(&app, &id).await?;
    if let Some(proxy) = proxy_id.as_deref() {
        probe_entry(&app, proxy).await;
    }
    let account = {
        let accounts = app.state::<Accounts>();
        let store = accounts.0.lock().expect("account store poisoned");
        store.get(&id).cloned()
    };
    Ok(serde_json::json!({ "ok": true, "account": account }))
}

/// Reopens the account's open windows on its (new) route, if it had any.
async fn reopen_on_new_route(app: &AppHandle, id: &str) -> Result<Option<String>, String> {
    let had_windows = !accounts_open_windows(app.clone(), id.to_string()).is_empty();
    close_account_windows(app, id).await;
    // The old relay pointed at the old proxy; the next window gets a new one.
    app.state::<AccountWindows>().stop_relay(id);
    if !had_windows {
        return Ok(None);
    }
    // WebView2 keeps the profile locked for a moment after its window closes;
    // reopening too early fails with 0x8007139F.
    let partition = {
        let accounts = app.state::<Accounts>();
        let found = accounts.0.lock().expect("account store poisoned").get(id).map(|a| a.partition.clone());
        found
    };
    if let Some(partition) = partition {
        let windows = app.state::<AccountWindows>();
        if !windows.wait_profile_released(&partition, 5000).await {
            return Err("profil akun masih terkunci, coba lagi sebentar".into());
        }
    }
    accounts_open(app.clone(), id.to_string()).await.map(Some)
}

/// Opens the account in a standalone Muse window ("open window" icon).
#[tauri::command]
async fn accounts_open_window(app: AppHandle, id: String) -> Result<(), String> {
    // `accounts_open` builds the window through `WebviewWindowBuilder::build`,
    // which can only run on the thread that owns the (single-threaded) event
    // loop. Running it straight from the command's async task let the window
    // exist while its webview never loaded (blank account window).
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || {
        tauri::async_runtime::spawn(async move {
            if let Err(e) = accounts_open(handle, id).await {
                eprintln!("[musecore] membuka akun gagal: {e}");
            }
        });
    }) {
        return Err(format!("tidak bisa menjadwalkan jendela: {err}"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Proxy pool
// ---------------------------------------------------------------------------

#[tauri::command]
fn proxies_list(proxies: State<'_, Proxies>) -> Vec<ProxyView> {
    proxies.0.lock().expect("proxy store poisoned").list_view()
}

/// Adds a proxy. `null` means host:port was already in the pool.
///
/// Wrapped like the other proxy commands: Tauri renames the arguments of a
/// command whose result is a struct, but leaves `serde_json::Value` results as
/// serialised (the UI reads `berKredensial`, `probeTerakhir`, ...).
#[tauri::command]
fn proxies_add(proxies: State<'_, Proxies>, input: proxies::ProxyInput) -> Result<serde_json::Value, String> {
    if input.port == 0 {
        return Err("port harus 1-65535".into());
    }
    let mut store = proxies.0.lock().expect("proxy store poisoned");
    let added = store.add(input).map_err(|e| e.to_string())?;
    let view = added.as_ref().and_then(|entry| store.view(&entry.id));
    Ok(view.map(|v| serde_json::json!(v)).unwrap_or(serde_json::Value::Null))
}

#[tauri::command]
fn proxies_import(proxies: State<'_, Proxies>, text: String) -> Result<serde_json::Value, String> {
    let report = proxies
        .0
        .lock()
        .expect("proxy store poisoned")
        .import_text(&text)
        .map_err(|e| e.to_string())?;
    serde_json::to_value(report).map_err(|e| e.to_string())
}

#[tauri::command]
fn proxies_update(
    app: AppHandle,
    proxies: State<'_, Proxies>,
    id: String,
    patch: ProxyPatch,
) -> Result<serde_json::Value, String> {
    let list = proxies
        .0
        .lock()
        .expect("proxy store poisoned")
        .update(&id, patch)
        .map_err(|e| e.to_string())?;
    for view in &list {
        let _ = app.emit("pool:entry-changed", view.clone());
    }
    serde_json::to_value(list).map_err(|e| e.to_string())
}

/// Removes an entry. Refused while an account holds or locks it.
#[tauri::command]
fn proxies_remove(proxies: State<'_, Proxies>, id: String) -> Result<serde_json::Value, String> {
    let (result, entries) = {
        let mut store = proxies.0.lock().expect("proxy store poisoned");
        let result = store.remove(&id).map_err(|e| e.to_string())?;
        (result, store.list_view())
    };
    Ok(match result {
        Ok(()) => serde_json::json!({ "ok": true, "entries": entries }),
        Err(reason) => serde_json::json!({ "ok": false, "reason": reason, "entries": entries }),
    })
}

/// Probes entries one at a time, in order, announcing progress.
async fn probe_many(app: AppHandle, ids: Vec<String>) {
    let total = ids.len();
    let (mut ok, mut failed, mut warning) = (0usize, 0usize, 0usize);
    for (index, id) in ids.into_iter().enumerate() {
        app.state::<ProbeState>()
            .running
            .lock()
            .expect("probe state poisoned")
            .insert(id.clone());
        emit_progress(&app, true, index, total, ok, failed, warning);
        match probe_entry(&app, &id).await {
            Some(true) => {
                ok += 1;
                let bad_tag = {
                    let proxies = app.state::<Proxies>();
                    let pool = proxies.0.lock().expect("proxy store poisoned");
                    pool.view(&id).is_some_and(|v| v.status == proxies::Status::TagSalah)
                };
                if bad_tag {
                    warning += 1;
                }
            }
            Some(false) => failed += 1,
            None => {}
        }
        emit_progress(&app, true, index + 1, total, ok, failed, warning);
    }
    app.state::<ProbeState>().running.lock().expect("probe state poisoned").clear();
    emit_progress(&app, false, total, total, ok, failed, warning);
}

fn emit_progress(app: &AppHandle, running: bool, done: usize, total: usize, ok: usize, failed: usize, warning: usize) {
    let _ = app.emit(
        "pool:probe-progress",
        serde_json::json!({
            "running": running, "done": done, "total": total,
            "ok": ok, "failed": failed, "warning": warning
        }),
    );
}

/// Probes one entry and records the outcome. `Some(ok)`; `None` when gone.
async fn probe_entry(app: &AppHandle, id: &str) -> Option<bool> {
    let upstream = {
        let proxies = app.state::<Proxies>();
        let pool = proxies.0.lock().expect("proxy store poisoned");
        pool.upstream(id)?
    };
    let result = proxies::probe(&upstream).await;
    let view = {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        match &result {
            Ok((ip, country, latency)) => pool.record_alive(id, ip, country, *latency),
            Err(cause) => pool.record_failure(id, cause),
        }
        pool.view(id)
    };
    app.state::<ProbeState>()
        .running
        .lock()
        .expect("probe state poisoned")
        .remove(id);
    if let Some(view) = view {
        let _ = app.emit("pool:entry-changed", view);
    }
    Some(result.is_ok())
}

#[tauri::command]
fn proxies_probe_one(app: AppHandle, id: String) {
    // Fire and forget: the result arrives through `pool:entry-changed`.
    tauri::async_runtime::spawn(async move {
        probe_entry(&app, &id).await;
    });
}

#[tauri::command]
async fn proxies_probe_all(app: AppHandle) {
    let ids: Vec<String> = {
        let proxies = app.state::<Proxies>();
        let pool = proxies.0.lock().expect("proxy store poisoned");
        pool.list_view().into_iter().map(|v| v.id).collect()
    };
    probe_many(app, ids).await;
}

// ---------------------------------------------------------------------------
// Settings, app
// ---------------------------------------------------------------------------

#[tauri::command]
fn settings_get(settings: State<'_, Settings>) -> AppSettings {
    settings.0.lock().expect("settings poisoned").get()
}

#[tauri::command]
fn settings_set(app: AppHandle, patch: SettingsPatch) -> Result<AppSettings, String> {
    let next = app
        .state::<Settings>()
        .0
        .lock()
        .expect("settings poisoned")
        .update(patch)
        .map_err(|e| e.to_string())?;
    let _ = app.emit("settings:changed", next.clone());
    Ok(next)
}

#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            accounts_list,
            accounts_add,
            accounts_update,
            accounts_remove,
            accounts_open,
            accounts_open_windows,
            accounts_close,
            accounts_connect,
            accounts_cancel,
            accounts_set_proxy,
            accounts_change_proxy,
            accounts_open_window,
            proxies_list,
            proxies_add,
            proxies_import,
            proxies_update,
            proxies_remove,
            proxies_probe_one,
            proxies_probe_all,
            settings_get,
            settings_set,
            app_version,
        ])
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            println!("[musecore] data dir: {}", data_dir.display());
            app.manage(Accounts(Mutex::new(AccountStore::load(&data_dir))));
            app.manage(Proxies(Mutex::new(ProxyStore::load(&data_dir))));
            app.manage(Settings(Mutex::new(SettingsStore::load(&data_dir))));
            app.manage(ProbeState::default());

            let sessions = data_dir.join("sessions");
            std::fs::create_dir_all(&sessions)?;
            app.manage(AccountWindows::new(sessions));

            // Main window comes from `tauri.conf.json` (`app.windows`), so the
            // webview is created with `additionalBrowserArgs` before the first
            // navigation. Building it here created the webview after the
            // initial load was queued, which served a stale cached index.html
            // in the app's default WebView2 profile.
            if let Some(main) = app.get_webview_window("main") {
                println!("[musecore] main window: {}", main.url()?);
            }

            // Optional experiment: a second window through the local proxy relay.
            // (In a debug build the main window is up by now, so its WebView2
            // environment exists; building both at the same instant fails with
            // 0x8007139F.)
            if let Some(upstream) = proxy::upstream_from_env() {
                let (tx, rx) = tokio::sync::watch::channel(false);
                let port = tauri::async_runtime::block_on(relay::start(upstream.clone(), rx))?;
                println!("[experiment] relay listening on 127.0.0.1:{port}");

                let check = std::env::var("MUSE_CHECK_URL")
                    .unwrap_or_else(|_| "https://ipwho.is/".into());
                let proxy_arg = format!(
                    "--proxy-server=socks5://127.0.0.1:{port} --proxy-bypass-list=<-loopback>"
                );
                tauri::webview::WebviewWindowBuilder::new(app, "muse", tauri::WebviewUrl::External(check.parse()?))
                    .title("Musecore — proxy experiment")
                    .inner_size(960.0, 700.0)
                    .additional_browser_args(&proxy_arg)
                    .build()?;
                std::mem::forget(tx);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // A closed account window must also stop its relay once it was the
            // account's last one.
            if let tauri::WindowEvent::Destroyed = event {
                if let Some(windows) = window.try_state::<AccountWindows>() {
                    windows.forget(window.label());
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to start Musecore");
}
