#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Musecore — Tauri + Rust.
//!
//! Rust counterpart of the Electron app (`muse-core-bak`): account persistence
//! (`accounts.json`), one Muse window per account with its own WebView2 profile
//! folder, the proxy pool (`pool.json`) with relay + probe, tabs / split view,
//! Muse profile discovery (login/avatar/name), unread + toast + background
//! monitor, the system tray and the React UI (`ui/`). Auto-update is off.

mod accounts;
mod backup;
mod meter;
mod monitor;
mod notifications;
mod profile;
mod proxies;
mod proxy;
mod quota_groups;
mod route;
mod secrets;
mod relay;
mod settings;
mod skill_send;
mod tabs;
mod timezone;
mod tray;
mod tunnel;
mod usage;
mod vps;
mod webshare;
mod windows;
mod xray;

use accounts::{Account, AccountInput, AccountPatch, AccountStore};
use proxies::{ProxyPatch, ProxyStore, ProxyView};
use settings::{AppSettings, SettingsPatch, SettingsStore};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use serde::Serialize;
use windows::{AccountWindows, WindowSpec};

/// Account list + mutations, shared across IPC calls.
struct Accounts(Mutex<AccountStore>);

/// Proxy pool, shared across IPC calls.
struct Proxies(Mutex<ProxyStore>);

/// VPS profiles + settings (`vps.json`), shared across IPC calls.
struct Vps(Mutex<vps::VpsStore>);

/// App settings (theme, language, sidebar), shared across IPC calls.
pub struct Settings(Mutex<SettingsStore>);

/// Progress of the pool prober, same shape as Electron's `ProbeStatus`.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProbeStatus {
    running: bool,
    total: usize,
    done: usize,
    ok: usize,
    /// Entries where the proxy did not answer at all.
    failed: usize,
    /// Alive, but bad tag or country not verifiable (not a failure).
    warning: usize,
    /// Entry currently being probed (for the progress line).
    current: Option<String>,
}

/// Pool prober shared state (Electron `PoolProber`): streams progress and
/// results, and can be cancelled at any point. Cancelling leaves the remaining
/// entries untouched (they keep their previous status).
#[derive(Default)]
struct ProbeState {
    status: Mutex<ProbeStatus>,
    cancelled: std::sync::atomic::AtomicBool,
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

/// Lets the hidden monitor re-check which accounts need a background tab.
fn refresh_monitor(app: &AppHandle) {
    if let Some(monitor) = app.try_state::<monitor::Monitor>() {
        let state = monitor.inner().clone();
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            state.start(&handle);
        });
    }
}
/// Pushes the visible account list to the sidebar and refreshes tab/panel
/// headers (mirrors Electron's `notifyListChanged`).
fn notify_list_changed(app: &AppHandle) {
    let list: Vec<Account> = app
        .try_state::<Accounts>()
        .map(|accounts| {
            accounts
                .0
                .lock()
                .expect("account store poisoned")
                .list()
                .into_iter()
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let _ = app.emit("accounts:list-changed", list);
    tabs::emit(app);
    refresh_monitor(app);
    tray::refresh(app);
}

#[tauri::command]
fn accounts_add(app: AppHandle, accounts: State<'_, Accounts>, input: Option<AccountInput>) -> Result<Account, String> {
    let account = accounts
        .0
        .lock()
        .expect("account store poisoned")
        .create(input.unwrap_or_default())
        .map_err(|e| e.to_string())?;
    notify_list_changed(&app);
    Ok(account)
}

/// Selectable timezones for the account "world time" dropdown, with the
/// effective timezone per account right now (`accountId -> IANA id`, absent
/// when the account follows the PC clock).
#[tauri::command]
fn accounts_timezones(app: AppHandle) -> serde_json::Value {
    let mut effective = serde_json::Map::new();
    let mut explicit = serde_json::Map::new();
    let mut auto = serde_json::Map::new();
    let mut locale_effective = serde_json::Map::new();
    let mut locale_auto = serde_json::Map::new();
    // Every stored account, hidden unconfirmed ones included: the add-account
    // popup reads its effective zone before the account is listed.
    let stored: Vec<(String, String)> = app
        .try_state::<Accounts>()
        .map(|accounts| {
            let store = accounts.0.lock().expect("account store poisoned");
            store
                .all_ids()
                .into_iter()
                .filter_map(|id| store.get(&id).map(|a| (id, a.timezone.clone())))
                .collect()
        })
        .unwrap_or_default();
    for (id, tz) in stored {
        if !tz.is_empty() {
            explicit.insert(id.clone(), serde_json::Value::String(tz));
        }
        if let Some(zone) = timezone::effective_for(&app, &id) {
            effective.insert(id.clone(), serde_json::Value::String(zone));
        }
        if let Some(zone) = timezone::auto_for(&app, &id) {
            auto.insert(id.clone(), serde_json::Value::String(zone));
        }
        if let Some(loc) = timezone::locale_effective_for(&app, &id) {
            locale_effective.insert(id.clone(), serde_json::Value::String(loc));
        }
        if let Some(loc) = timezone::locale_auto_for(&app, &id) {
            locale_auto.insert(id, serde_json::Value::String(loc));
        }
    }
    serde_json::json!({
        "options": timezone::options(),
        "effective": effective,
        "explicit": explicit,
        "auto": auto,
        "localeOptions": timezone::locale_options(),
        "localeEffective": locale_effective,
        "localeAuto": locale_auto
    })
}

/// Pre-entry connection check: confirms the exit IP, location (country/city)
/// and timezone an account will use before its Muse browser opens.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RouteCheck {
    ok: bool,
    ip: Option<String>,
    country: Option<String>,
    city: Option<String>,
    error: Option<String>,
    /// `vps`, `proxy` or `direct`.
    route: String,
    /// Profile / pool entry name or `host:port` for display.
    route_label: String,
    /// Effective IANA timezone (explicit or automatic), `None` = PC clock.
    timezone: Option<String>,
    /// Automatic zone (route country), when known.
    auto_timezone: Option<String>,
    /// Explicit choice stored on the account (empty = auto).
    explicit_timezone: String,
}

async fn check_account_route(app: &AppHandle, account: &Account) -> RouteCheck {
    // Effective route: bound VPS tunnel online -> pool proxy -> direct.
    let mut route = "direct".to_string();
    let mut label = String::new();
    let mut upstream: Option<proxy::Upstream> = None;
    if let Some(vps_id) = account.vps_id.as_deref() {
        let port = app
            .try_state::<tunnel::Tunnel>()
            .and_then(|t| t.0.get(vps_id))
            .and_then(|r| r.status().socks_port());
        if let Some(port) = port {
            route = "vps".into();
            label = app
                .try_state::<Vps>()
                .and_then(|v| v.0.lock().ok().and_then(|s| s.get(vps_id).map(|p| p.name.clone())))
                .unwrap_or_else(|| vps_id.to_string());
            upstream = Some(proxy::Upstream {
                kind: proxy::Kind::Socks5,
                host: "127.0.0.1".into(),
                port,
                username: None,
                password: None,
            });
        }
    }
    if upstream.is_none() {
        if let Some(pid) = account.proxy_id.as_deref() {
            let entry = app
                .try_state::<Proxies>()
                .and_then(|p| p.0.lock().ok().and_then(|pool| {
                    pool.upstream(pid).map(|u| (u, pool.view(pid)))
                }));
            if let Some((up, view)) = entry {
                route = "proxy".into();
                label = view
                    .map(|v| format!("{}:{}", v.host, v.port))
                    .unwrap_or_else(|| pid.to_string());
                upstream = Some(up);
            }
        }
    }
    let details = proxies::exit_details_through(upstream.as_ref()).await;
    let explicit = account.timezone.clone();
    let auto = timezone::auto_for(app, &account.id);
    let timezone = timezone::effective_for(app, &account.id);
    match details {
        Some(info) => RouteCheck {
            ok: true,
            ip: Some(info.ip),
            country: info.country,
            city: info.city,
            error: None,
            route,
            route_label: label,
            timezone,
            auto_timezone: auto,
            explicit_timezone: explicit,
        },
        None => RouteCheck {
            ok: false,
            ip: None,
            country: None,
            city: None,
            error: Some("tidak bisa membaca IP keluar lewat rute ini".into()),
            route,
            route_label: label,
            timezone,
            auto_timezone: auto,
            explicit_timezone: explicit,
        },
    }
}

/// Confirms exit IP + location + timezone for an account's current route.
#[tauri::command]
async fn accounts_check_route(app: AppHandle, id: String) -> Result<RouteCheck, String> {
    let account = {
        let accounts = app.state::<Accounts>();
        let store = accounts.0.lock().expect("account store poisoned");
        store.get(&id).cloned().ok_or("akun tidak ditemukan")?
    };
    Ok(check_account_route(&app, &account).await)
}

/// Updates an account. A label change from the UI is a manual rename, so it
/// stops the profile name from overwriting it later (same rule as Electron).
#[tauri::command]
fn accounts_update(app: AppHandle, accounts: State<'_, Accounts>, id: String, patch: AccountPatch) -> Result<Option<Account>, String> {
    let mut patch = patch;
    if patch.label.is_some() {
        patch.name_edited = Some(true);
    }
    let before_tz = accounts
        .0
        .lock()
        .expect("account store poisoned")
        .get(&id)
        .map(|a| (a.timezone.clone(), a.locale.clone()))
        .unwrap_or_default();
    let updated = accounts
        .0
        .lock()
        .expect("account store poisoned")
        .update(&id, patch)
        .map_err(|e| e.to_string())?;
    if let Some(ref acc) = updated {
        let _ = app.emit("accounts:changed", acc);
    }
    // Slot fields (colour/photo/status/focal) also change the account list
    // view and the session monitor; push the whole list + refresh watchers.
    notify_list_changed(&app);
    // A new timezone applies to the live views right away (no reload needed).
    if updated.as_ref().is_some_and(|a| (a.timezone.clone(), a.locale.clone()) != before_tz) {
        timezone::apply_account_views(&app, &id);
    }
    Ok(updated)
}

/// Sleep: close the account's tabs and mark it asleep with no unread badge
/// (mirrors Electron `accounts:sleep`).
#[tauri::command]
async fn accounts_sleep(app: AppHandle, id: String) -> Result<(), String> {
    let exists = {
        let accounts = app.state::<Accounts>();
        let store = accounts.0.lock().expect("account store poisoned");
        let found = store.get(&id).is_some();
        found
    };
    if !exists {
        return Ok(());
    }
    tabs::close_for_account(&app, &id);
    let updated = {
        let accounts = app.state::<Accounts>();
        let mut store = accounts.0.lock().expect("account store poisoned");
        let result = store
            .update(&id, AccountPatch { asleep: Some(true), unread: Some(0), ..Default::default() })
            .map_err(|e| e.to_string())?;
        result
    };
    if let Some(ref acc) = updated {
        let _ = app.emit("accounts:changed", acc.clone());
    }
    // Electron: tabManager.announce + notifyActive (tabs:changed, active-changed, unread).
    tabs::emit(&app);
    let active = app
        .try_state::<tabs::Tabs>()
        .and_then(|tabs| tabs.active_account_id());
    let _ = app.emit("accounts:active-changed", active);
    refresh_monitor(&app);
    Ok(())
}

/// Wake: only clear the asleep flag (its tabs reopen when shown).
#[tauri::command]
fn accounts_wake(app: AppHandle, id: String) -> Result<(), String> {
    let exists = {
        let accounts = app.state::<Accounts>();
        let store = accounts.0.lock().expect("account store poisoned");
        let found = store.get(&id).is_some();
        found
    };
    if !exists {
        return Ok(());
    }
    let updated = {
        let accounts = app.state::<Accounts>();
        let mut store = accounts.0.lock().expect("account store poisoned");
        let result = store
            .update(&id, AccountPatch { asleep: Some(false), ..Default::default() })
            .map_err(|e| e.to_string())?;
        result
    };
    if let Some(ref acc) = updated {
        let _ = app.emit("accounts:changed", acc.clone());
    }
    refresh_monitor(&app);
    Ok(())
}
/// Opens an http(s) link in the system browser (Electron `app:openExternal`).
///
/// Never goes through `cmd /C start`: cmd.exe evaluates `&`, `|`, `^`, `%`
/// and quotes inside the URL as shell syntax. `ShellExecuteW` hands the
/// validated URL straight to the default browser (no shell involved).
#[tauri::command]
fn app_open_external(url: String) -> Result<(), String> {
    open_external_url(&url)
}

/// Opens a validated http(s) URL in the default browser. Shared by the UI
/// command and the account-webview link handler in `tabs`.
pub(crate) fn open_external_url(url: &str) -> Result<(), String> {
    let parsed = url::Url::parse(url).map_err(|_| "URL tidak valid".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Ok(());
    }
    #[cfg(windows)]
    {
        use ::windows::core::{HSTRING, PCWSTR};
        use ::windows::Win32::UI::Shell::ShellExecuteW;
        use ::windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verb = HSTRING::from("open");
        let target = HSTRING::from(parsed.as_str());
        let result = unsafe {
            ShellExecuteW(
                None,
                &verb,
                &target,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecuteW returns a value > 32 on success.
        if result.0 as isize <= 32 {
            return Err("gagal membuka browser".into());
        }
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(parsed.as_str()).spawn();
    }
    Ok(())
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

    // Stop the account's hidden monitor view first: it shares the account's
    // profile folder, so leaving it open kept WebView2 holding the folder.
    if let Some(monitor) = app.try_state::<monitor::Monitor>() {
        monitor.inner().stop_account_and_wait(&app, &id).await;
    }
    close_account_windows(&app, &id).await;
    tabs::close_for_account_and_wait(&app, &id).await;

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
    {
        // Deleting the account releases its VPS binding/lock too.
        let vps = app.state::<Vps>();
        vps.0.lock().expect("vps store poisoned").release_account(&id);
    }

    notify_list_changed(&app);
    // Electron: show the first remaining account, else tell the UI there is no
    // active account.
    let remaining = {
        let accounts = app.state::<Accounts>();
        let store = accounts.0.lock().expect("account store poisoned");
        let first = store.list().first().map(|acc| acc.id.clone());
        first
    };
    if let Some(next) = remaining {
        let _ = accounts_show(app.clone(), next).await;
    } else {
        let _ = app.emit("accounts:active-changed", Option::<String>::None);
    }
    // Wipe the profile folder in the background: WebView2 can hold its files
    // for a moment (or until its browser process exits), and the user should
    // not wait on that to see the account gone. Retry until it is really gone.
    let wipe_app = app.clone();
    let wipe_partition = account.partition.clone();
    tauri::async_runtime::spawn(async move {
        for attempt in 0..80 {
            let sessions = wipe_app.state::<AccountWindows>().sessions_dir().to_path_buf();
            match windows::wipe_profile(&sessions, &wipe_partition) {
                Ok(()) => return,
                Err(e) => {
                    if attempt == 79 {
                        eprintln!("[musecore] profil akun tidak bisa dihapus: {wipe_partition}: {e}");
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                }
            }
        }
    });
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
        windows.forget(app, &label);
    }
    closed
}

/// Accounts account whose Muse is shown in the main window's tab.
///
/// The tab stores its own view (profile folder + relay), so viewing starts the
/// tab; the account's standalone window is untouched. A second call focuses.
#[tauri::command]
async fn accounts_show(app: AppHandle, id: String) -> Result<String, String> {
    let account = {
        let accounts = app.state::<Accounts>();
        let found = accounts.0.lock().expect("account store poisoned").get(&id).cloned();
        found
    };
    let Some(account) = account else {
        return Err("akun tidak ditemukan".into());
    };
    // Not confirmed yet: it has no connection and must not reach Muse.
    if !account.siap {
        return Err("akun belum siap".into());
    }
    // A sleeping account stays asleep until its sleep/wake button wakes it:
    // clicking the card (or picking it from the tray / a toast) is a no-op.
    if account.asleep {
        return Ok(String::new());
    }
    // Bring the main window forward (from the tray / second launch too).
    tray::show_main(&app);
    // `tabs::open` pushes tabs:changed + accounts:active-changed and clears unread.
    crate::route::gate_for(&app, &id)?;
    // The hidden monitor view shares this account's profile folder: stop it
    // before the tab view opens (it would otherwise race for the folder).
    if let Some(monitor) = app.try_state::<monitor::Monitor>() {
        monitor.inner().stop_account_and_wait(&app, &id).await;
    }
    let tab = tabs::open(&app, &id).await?;
    // "Terakhir dibuka" for the account slot detail.
    let opened = {
        let accounts = app.state::<Accounts>();
        let mut store = accounts.0.lock().expect("account store poisoned");
        store.mark_opened(&id).ok().flatten()
    };
    if let Some(acc) = opened {
        let _ = app.emit("accounts:changed", acc);
        notify_list_changed(&app);
    }
    Ok(tab)
}

/// Header "Open in a new window" / sidebar: the standalone Muse window.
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
    // Same guards as `accounts_show`: an unconfirmed or sleeping account has
    // no connection to open, so a standalone window must not be created for it.
    if !account.siap {
        return Err("akun belum siap".into());
    }
    if account.asleep {
        return Ok(String::new());
    }

    // "Wajib lewat VPS": no standalone Muse window without its bound VPS tunnel.
    crate::route::gate_for(&app, &account.id)?;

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
    let label = windows.open(&app, spec).await?;
    // Opening the standalone window counts as "Terakhir dibuka" as well.
    let opened = {
        let accounts = app.state::<Accounts>();
        let mut store = accounts.0.lock().expect("account store poisoned");
        store.mark_opened(&account.id).ok().flatten()
    };
    if let Some(acc) = opened {
        let _ = app.emit("accounts:changed", acc);
        notify_list_changed(&app);
    }
    Ok(label)
}

/// Account shown in the focused tab (Electron `accounts:active`).
#[tauri::command]
fn accounts_active(app: AppHandle) -> Option<String> {
    app.try_state::<tabs::Tabs>().and_then(|tabs| tabs.active_account_id())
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

/// Account ids that currently have at least one standalone Muse window open
/// (the account slot detail blocks deleting those slots).
#[tauri::command]
fn accounts_open_ids(app: AppHandle) -> Vec<String> {
    let ids: Vec<String> = {
        let accounts = app.state::<Accounts>();
        let store = accounts.0.lock().expect("account store poisoned");
        store.list().into_iter().map(|a| a.id.clone()).collect()
    };
    let Some(windows) = app.try_state::<AccountWindows>() else {
        return Vec::new();
    };
    ids.into_iter()
        .filter(|id| windows.open_labels(id).iter().any(|label| app.get_webview_window(label).is_some()))
        .collect()
}

/// Refreshes the Muse usage/quantum snapshots of signed-in accounts that
/// have a live view (tab or hidden monitor). Returns the updated count.
#[tauri::command]
async fn usage_refresh(app: AppHandle) -> Result<usize, String> {
    Ok(usage::refresh_all(&app).await)
}

/// Account ids with a hidden background monitor tab running (session screen).
#[tauri::command]
fn accounts_monitored(app: AppHandle) -> Vec<String> {
    app.try_state::<monitor::Monitor>()
        .map(|monitor| monitor.active_ids())
        .unwrap_or_default()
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
        notify_list_changed(&app);
        return Ok(serde_json::json!({ "ok": true, "account": account }));
    }
    {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        pool.release_account(&id).map_err(|e| e.to_string())?;
        for view in pool.list_view() {
            let _ = app.emit("pool:entry-changed", view);
        }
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
    notify_list_changed(&app);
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
    if let Some(monitor) = app.try_state::<monitor::Monitor>() {
        monitor.inner().stop_account_and_wait(&app, &id).await;
    }
    close_account_windows(&app, &id).await;
    tabs::close_for_account_and_wait(&app, &id).await;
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
    // An unconfirmed account never had a profile folder: waiting 3 seconds
    // for a WebView2 that never started only made the popup feel stuck.
    if windows.profile_dir(&account.partition).exists() {
        windows.wait_profile_released(&account.partition, 3000).await;
        let _ = windows::wipe_profile(windows.sessions_dir(), &account.partition);
    }
    notify_list_changed(&app);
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
        notify_list_changed(&app);
        // Same route but the tag/probe country may differ; keep the clock in sync.
        timezone::apply_account_views(&app, &id);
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
    notify_list_changed(&app);

    if let Some(proxy) = proxy_id.as_deref() {
        let upstream = {
            let proxies = app.state::<Proxies>();
            let pool = proxies.0.lock().expect("proxy store poisoned");
            pool.upstream(proxy)
        };
        let reachable = match upstream {
            Some(upstream) => proxies::probe(&upstream).await.ok,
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
            notify_list_changed(&app);
            return Ok(serde_json::json!({ "ok": false, "reason": "unreachable" }));
        }
    }

    reopen_on_new_route(&app, &id).await?;
    if let Some(proxy) = proxy_id.as_deref() {
        // Probe the new entry in the background: the route is already applied
        // and the popup should close without waiting on the lookup services.
        let probe_app = app.clone();
        let probe_id = proxy.to_string();
        tauri::async_runtime::spawn(async move {
            let _ = run_probe_entry(&probe_app, &probe_id).await;
        });
    }
    let account = {
        let accounts = app.state::<Accounts>();
        let store = accounts.0.lock().expect("account store poisoned");
        store.get(&id).cloned()
    };
    Ok(serde_json::json!({ "ok": true, "account": account }))
}

/// Stops the views a route change replaces for the given accounts: standalone
/// account windows, tab views, their pool relays and the hidden monitor views.
///
/// Only things that exist (or can be recreated for an account that still has
/// a tab) are touched; accounts with nothing open stay untouched.
pub async fn close_views_for_route(app: &AppHandle, account_ids: &[String]) {
    let monitor = app
        .try_state::<monitor::Monitor>()
        .map(|state| state.inner().clone());
    if let Some(monitor) = &monitor {
        for id in account_ids {
            monitor.stop_account_and_wait(app, id).await;
        }
    }
    for id in account_ids {
        let labels = app
            .try_state::<AccountWindows>()
            .map(|w| w.open_labels(id))
            .unwrap_or_default();
        for label in &labels {
            close_one_window(app, label).await;
        }
        if let Some(tabs_state) = app.try_state::<tabs::Tabs>() {
            let has_tab = tabs_state.tab_for(id).is_some();
            if has_tab {
                tabs::close_views_for_account(app, id).await;
            }
        }
    }
}

/// Closes one standalone account window and stops tracking it. When it was
/// the account's last window, `AccountWindows::forget` stops the account's
/// relay too.
async fn close_one_window(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.close();
    }
    if let Some(windows) = app.try_state::<AccountWindows>() {
        windows.forget(app, label);
    }
    // Let WebView2 actually drop the window's handles before the profile is
    // waited on.
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
}

/// Closes and reopens the account's open views on its current route, if it
/// had any. Close first, then recreate, so the old views never keep an exit
/// through the previous route.
async fn reopen_account_views(app: &AppHandle, id: &str) -> Result<Option<String>, String> {
    let had_windows = !accounts_open_windows(app.clone(), id.to_string()).is_empty();
    let had_tab = app.try_state::<tabs::Tabs>().is_some_and(|tabs| tabs.tab_for(id).is_some());
    // The hidden monitor view shares the account's profile folder (and was
    // born on the old route): stop it before touching the account's views, and
    // let the monitor restart it on the new route afterwards.
    let monitor = app
        .try_state::<monitor::Monitor>()
        .map(|state| state.inner().clone());
    if let Some(monitor) = &monitor {
        monitor.stop_account_and_wait(app, id).await;
    }
    if !had_windows && !had_tab {
        if let Some(monitor) = &monitor {
            monitor.start(app);
        }
        return Ok(None);
    }
    // A blocked account ("Wajib lewat VPS", its bound VPS profile offline)
    // keeps no view: the tab stays in the strip blocked and reopens when the
    // route is allowed.
    let allowed = !crate::route::is_blocked(app, id);
    let labels = app
        .try_state::<AccountWindows>()
        .map(|w| w.open_labels(id))
        .unwrap_or_default();
    for label in &labels {
        close_one_window(app, label).await;
    }
    // The old relay pointed at the old proxy; the next view gets a new one.
    app.state::<AccountWindows>().stop_relay(id);
    if had_tab {
        // Close the tab views first: the profile folder must be released
        // before it can be used again on the new route.
        tabs::close_views_for_account(app, id).await;
    }
    if !allowed {
        if had_tab {
            tabs::block_account(app, id);
        }
        if let Some(monitor) = &monitor {
            monitor.start(app);
        }
        return Ok(None);
    }
    let partition = {
        let accounts = app.state::<Accounts>();
        let found = accounts.0.lock().expect("account store poisoned").get(id).map(|a| a.partition.clone());
        found
    };
    if let Some(partition) = partition {
        let windows = app.state::<AccountWindows>();
        if !windows.wait_profile_released(&partition, 5000).await {
            // The reopen failed, but the monitor must still come back: it was
            // stopped above and leaving it off would silently end monitoring
            // for this account until the next route change.
            if let Some(monitor) = &monitor {
                monitor.start(app);
            }
            return Err("profil akun masih terkunci, coba lagi sebentar".into());
        }
    }
    if had_tab {
        // Electron reloadAccount: keep tab order and split panel slots. The
        // old views are bound to the closed relay, so they are recreated under
        // the same tab id on the new route (with the new relay args).
        let account = {
            let accounts = app.state::<Accounts>();
            let found = accounts.0.lock().expect("account store poisoned").get(id).cloned();
            found
        };
        if let Some(account) = account {
            let upstream = account.proxy_id.as_deref().and_then(|pid| {
                let proxies = app.state::<Proxies>();
                let pool = proxies.0.lock().expect("proxy store poisoned");
                pool.upstream(pid)
            });
            let args = app
                .state::<AccountWindows>()
                .view_args(app, &account.id, upstream)
                .await
                .unwrap_or(None);
            tabs::recreate_views(app, id, args);
        }
    }
    if let Some(monitor) = &monitor {
        monitor.start(app);
    }
    if had_windows {
        schedule_accounts_open(app, id);
    }
    Ok(None)
}

/// Reopens the account's open windows on its (new) route, if it had any.
async fn reopen_on_new_route(app: &AppHandle, id: &str) -> Result<Option<String>, String> {
    reopen_account_views(app, id).await
}

/// Schedules `accounts_open` on the main thread (the builder can only run on
/// the event-loop thread; calling it from a tokio task opened blank windows).
fn schedule_accounts_open(app: &AppHandle, id: &str) {
    let handle = app.clone();
    let id = id.to_string();
    if let Err(err) = app.run_on_main_thread(move || {
        tauri::async_runtime::spawn(async move {
            if let Err(e) = accounts_open(handle, id).await {
                eprintln!("[musecore] membuka akun gagal: {e}");
            }
        });
    }) {
        eprintln!("[musecore] tidak bisa menjadwalkan jendela: {err}");
    }
}

/// Reopens only the given accounts' views (a VPS profile's tunnel flipped, or
/// an account's VPS binding changed). Other accounts keep their views.
pub async fn reopen_accounts_for_route(app: &AppHandle, account_ids: &[String]) {
    let ids: Vec<String> = {
        let Some(accounts) = app.try_state::<crate::Accounts>() else {
            return;
        };
        let store = accounts.0.lock().expect("account store poisoned");
        account_ids
            .iter()
            .filter(|id| store.get(id).is_some())
            .cloned()
            .collect()
    };
    if ids.is_empty() {
        return;
    }
    close_views_for_route(app, &ids).await;
    for id in &ids {
        let _ = reopen_account_views(app, id).await;
    }
    if let Some(monitor) = app.try_state::<monitor::Monitor>() {
        monitor.inner().start(app);
    }
}

/// Reopens every account's views on its current route (e.g. "Wajib lewat VPS"
/// was turned on/off): closes first, then recreates, so the old views never
/// keep an exit through the previous route.
pub async fn reopen_all_for_route(app: &AppHandle) {
    let account_ids: Vec<String> = {
        let Some(accounts) = app.try_state::<crate::Accounts>() else {
            return;
        };
        let store = accounts.0.lock().expect("account store poisoned");
        store.list().into_iter().map(|a| a.id.clone()).collect()
    };
    close_views_for_route(app, &account_ids).await;
    for id in &account_ids {
        let _ = reopen_account_views(app, id).await;
    }
    if let Some(monitor) = app.try_state::<monitor::Monitor>() {
        let state = monitor.inner().clone();
        state.start(app);
    }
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

/// Pindahkan baris proxy naik/turun dalam urutan manual persisten.
#[tauri::command]
fn proxies_reorder(
    proxies: State<'_, Proxies>,
    id: String,
    direction: i64,
) -> Result<serde_json::Value, String> {
    let list = proxies
        .0
        .lock()
        .expect("proxy store poisoned")
        .reorder(&id, direction)
        .map_err(|e| e.to_string())?;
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

/// Emits the current prober status on `pool:probe-progress`.
fn emit_probe_progress(app: &AppHandle, status: &ProbeStatus) {
    let _ = app.emit("pool:probe-progress", status.clone());
}

fn probe_status(app: &AppHandle) -> ProbeStatus {
    app.state::<ProbeState>().status.lock().expect("probe state poisoned").clone()
}

fn set_probe_status<F: FnOnce(&mut ProbeStatus)>(app: &AppHandle, update: F) -> ProbeStatus {
    let state = app.state::<ProbeState>();
    let mut guard = state.status.lock().expect("probe state poisoned");
    update(&mut guard);
    guard.clone()
}

fn probe_cancelled(app: &AppHandle) -> bool {
    app.state::<ProbeState>().cancelled.load(std::sync::atomic::Ordering::SeqCst)
}

fn upstream_of(app: &AppHandle, id: &str) -> Option<proxy::Upstream> {
    let proxies = app.state::<Proxies>();
    let pool = proxies.0.lock().expect("proxy store poisoned");
    pool.upstream(id)
}

/// Runs the lookups for one entry and records the outcome like Electron's
/// `PoolProber.runEntry`: probe through the entry; if the outcome says the
/// proxy is not usable, an alive check decides whether it is a bad tag
/// (alive, warning) or actually dead. Returns `(ok, warning, failed)`.
async fn run_probe_entry(app: &AppHandle, id: &str) -> (usize, usize, usize) {
    let Some(upstream) = upstream_of(app, id) else { return (0, 0, 0) };
    if probe_cancelled(app) {
        return (0, 0, 0);
    }
    let outcome = proxies::probe(&upstream).await;
    if probe_cancelled(app) {
        return (0, 0, 0);
    }
    let updated = {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        pool.record_probe(id, &outcome)
    };
    let Some(view) = updated else { return (0, 0, 0) };
    let _ = app.emit("pool:entry-changed", view.clone());

    // Fallback alive check: a working proxy may simply not give a country, or
    // the lookup service may have failed; a tag mismatch is a warning, only a
    // proxy that does not answer at all counts as failed.
    if view.status != proxies::Status::Bebas && view.status != proxies::Status::Dipegang {
        let Some(second) = upstream_of(app, id) else { return (0, 0, 0) };
        let alive = proxies::exit_info_through(&second, true).await;
        if probe_cancelled(app) {
            return (0, 0, 0);
        }
        if let Some(info) = alive {
            let next = {
                let proxies = app.state::<Proxies>();
                let mut pool = proxies.0.lock().expect("proxy store poisoned");
                pool.record_alive_outcome(id, info, outcome.latency_ms)
            };
            if let Some(next) = next {
                let bad_tag = next.status == proxies::Status::TagSalah;
                let _ = app.emit("pool:entry-changed", next);
                return if bad_tag { (0, 1, 0) } else { (1, 0, 0) };
            }
        }
    }

    if !outcome.ok {
        return (0, 0, 1);
    }
    if view.status == proxies::Status::TagSalah {
        return (0, 1, 0);
    }
    (1, 0, 0)
}
/// Probes one entry and reports it like a one-item batch (Electron `probeOne`).
async fn probe_one(app: &AppHandle, id: String) {
    let label = {
        let proxies = app.state::<Proxies>();
        let pool = proxies.0.lock().expect("proxy store poisoned");
        pool.view(&id).map(|v| format!("{}:{}", v.host, v.port))
    };
    let Some(label) = label else { return };
    {
        let state = app.state::<ProbeState>();
        state.cancelled.store(false, std::sync::atomic::Ordering::SeqCst);
        let status = set_probe_status(app, |s| {
            *s = ProbeStatus {
                running: true,
                total: 1,
                done: 0,
                ok: 0,
                failed: 0,
                warning: 0,
                current: Some(label),
            };
        });
        emit_probe_progress(app, &status);
    }
    let (ok, warning, failed) = run_probe_entry(app, &id).await;
    let status = set_probe_status(app, |s| {
        s.running = false;
        s.done = 1;
        s.ok = ok;
        s.warning = warning;
        s.failed = failed;
        s.current = None;
    });
    emit_probe_progress(app, &status);
}

/// Probes every entry (or only the given ids). No-op while a batch runs
/// (Electron `probeMany`: concurrency 5 workers sharing one status).
async fn probe_many(app: &AppHandle, ids: Vec<String>) {
    if probe_status(app).running {
        return;
    }
    app.state::<ProbeState>().cancelled.store(false, std::sync::atomic::Ordering::SeqCst);
    let total = ids.len();
    let status = set_probe_status(app, |s| {
        *s = ProbeStatus {
            running: true,
            total,
            done: 0,
            ok: 0,
            failed: 0,
            warning: 0,
            current: None,
        };
    });
    emit_probe_progress(app, &status);
    if ids.is_empty() {
        let status = set_probe_status(app, |s| s.running = false);
        emit_probe_progress(app, &status);
        return;
    }
    let queue = std::sync::Arc::new(std::sync::Mutex::new(ids.into_iter()));
    let concurrency = 5usize.min(total);
    let mut handles = Vec::new();
    for _ in 0..concurrency {
        let app = app.clone();
        let queue = queue.clone();
        handles.push(tauri::async_runtime::spawn(async move {
            loop {
                if app.state::<ProbeState>().cancelled.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                let next = queue.lock().expect("probe queue poisoned").next();
                let Some(id) = next else { break };
                let label = {
                    let proxies = app.state::<Proxies>();
                    let pool = proxies.0.lock().expect("proxy store poisoned");
                    pool.view(&id).map(|v| format!("{}:{}", v.host, v.port))
                };
                let status = set_probe_status(&app, |s| s.current = label);
                emit_probe_progress(&app, &status);
                let (ok, warning, failed) = run_probe_entry(&app, &id).await;
                if app.state::<ProbeState>().cancelled.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                let status = set_probe_status(&app, |s| {
                    s.done += 1;
                    s.ok += ok;
                    s.warning += warning;
                    s.failed += failed;
                });
                emit_probe_progress(&app, &status);
            }
        }));
    }
    for handle in handles {
        let _ = handle.await;
    }
    let status = set_probe_status(app, |s| {
        s.running = false;
        s.current = None;
    });
    emit_probe_progress(app, &status);
}

/// Picks a file with the native Windows dialog (Electron `dialog.showSaveDialog`
/// / `showOpenDialog` replacement). `None` = canceled.
#[cfg(windows)]
fn pick_file(app: &AppHandle, title: &str, filter: &str, default_name: &str, save: bool) -> Option<String> {
    use ::windows::core::{PCWSTR, PWSTR};
    use ::windows::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST,
        OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    // Plain `Window` handle: `get_webview_window("main")` is None once the
    // main window owns child tab views.
    let owner = app
        .get_window("main")
        .and_then(|w| w.hwnd().ok())
        .unwrap_or_default();
    let wide = |value: &str| -> Vec<u16> { value.encode_utf16().chain(std::iter::once(0)).collect() };
    let title_w = wide(title);
    let filter_w = wide(filter);
    let default_w = wide(default_name);
    // Default extension follows the suggested file name (fallback: json).
    let ext = std::path::Path::new(default_name)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .unwrap_or("json");
    let ext_w = wide(ext);
    let mut file_buf: Vec<u16> = default_w.clone();
    file_buf.resize(1024, 0);
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrTitle: PCWSTR(title_w.as_ptr()),
        lpstrFilter: PCWSTR(filter_w.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrDefExt: PCWSTR(ext_w.as_ptr()),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut ofn).as_bool()
        } else {
            GetOpenFileNameW(&mut ofn).as_bool()
        }
    };
    if !ok {
        let _ = unsafe { CommDlgExtendedError() };
        return None;
    }
    let len = file_buf.iter().position(|c| *c == 0).unwrap_or(file_buf.len());
    Some(String::from_utf16_lossy(&file_buf[..len]))
}

#[cfg(not(windows))]
fn pick_file(_app: &AppHandle, _title: &str, _filter: &str, _default_name: &str, _save: bool) -> Option<String> {
    None
}

/// Runs the native file dialog on a blocking worker thread: the dialog is
/// modal and can stay open for minutes, which must not stall the async
/// runtime (other commands, timers and events keep running meanwhile).
async fn pick_file_async(
    app: &AppHandle,
    title: &str,
    filter: &str,
    default_name: &str,
    save: bool,
) -> Option<String> {
    let app = app.clone();
    let title = title.to_string();
    let filter = filter.to_string();
    let default_name = default_name.to_string();
    tokio::task::spawn_blocking(move || pick_file(&app, &title, &filter, &default_name, save))
        .await
        .ok()
        .flatten()
}

/// JSON export: writes the pool (passwords in plain text) to a file the user
/// picks. Account references are not part of the file.
#[tauri::command]
async fn proxies_export_json(app: AppHandle) -> serde_json::Value {
    let today = proxies::now_iso().chars().take(10).collect::<String>();
    let default_name = format!("musecore-pool-{today}.json");
    let filter = "JSON\0*.json\0\0";
    let Some(path) = pick_file_async(&app, "Export proxy pool (JSON)", filter, &default_name, true).await else {
        return serde_json::json!({ "ok": false, "reason": "canceled" });
    };
    let data = {
        let proxies = app.state::<Proxies>();
        let pool = proxies.0.lock().expect("proxy store poisoned");
        pool.export_json()
    };
    let count = data.proxies.len();
    match std::fs::write(&path, serde_json::to_string_pretty(&data).unwrap_or_default()) {
        Ok(()) => serde_json::json!({ "ok": true, "path": path, "count": count }),
        Err(err) => {
            eprintln!("[musecore] export JSON gagal: {err}");
            serde_json::json!({ "ok": false, "reason": "canceled" })
        }
    }
}

// ---------------------------------------------------------------------------
// Skill Library: import / export skill buatan pengguna (`customSkills`)
// ---------------------------------------------------------------------------

/// File format for skill export: `{ version, skills: [{ id, name, desc, content }] }`.
/// Accepts a bare array too on import, and fills missing ids.
fn normalize_imported_skills(value: &serde_json::Value) -> Result<Vec<settings::CustomSkill>, String> {
    let raw = match value {
        serde_json::Value::Array(items) => items.as_slice(),
        serde_json::Value::Object(obj) => obj
            .get("skills")
            .and_then(|v| v.as_array())
            .map(|v| v.as_slice())
            .ok_or_else(|| "format skill tidak dikenali".to_string())?,
        _ => return Err("format skill tidak dikenali".into()),
    };
    let mut out = Vec::new();
    let base_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    for (idx, item) in raw.iter().enumerate() {
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
        let content = item.get("content").and_then(|v| v.as_str()).unwrap_or("").trim();
        if name.is_empty() || content.is_empty() {
            continue;
        }
        let desc = item.get("desc").and_then(|v| v.as_str()).unwrap_or("").trim();
        let id = item
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("s-{base_ms}-{idx}"));
        out.push(settings::CustomSkill {
            id,
            name: name.to_string(),
            desc: desc.to_string(),
            content: content.to_string(),
        });
    }
    if out.is_empty() {
        return Err("tidak ada skill yang valid di file".into());
    }
    Ok(out)
}

/// Exports the user's own skills to a JSON file the user picks.
#[tauri::command]
async fn skills_export_json(app: AppHandle) -> serde_json::Value {
    let today = proxies::now_iso().chars().take(10).collect::<String>();
    let default_name = format!("musecore-skills-{today}.json");
    let filter = "JSON\0*.json\0\0";
    let Some(path) = pick_file_async(&app, "Ekspor Skill Library (JSON)", filter, &default_name, true).await else {
        return serde_json::json!({ "ok": false, "reason": "canceled" });
    };
    let skills = app
        .state::<Settings>()
        .0
        .lock()
        .expect("settings poisoned")
        .get()
        .custom_skills;
    let count = skills.len();
    let payload = serde_json::json!({ "version": 1, "skills": skills });
    match std::fs::write(&path, serde_json::to_string_pretty(&payload).unwrap_or_default()) {
        Ok(()) => serde_json::json!({ "ok": true, "path": path, "count": count }),
        Err(err) => {
            eprintln!("[musecore] export skill gagal: {err}");
            serde_json::json!({ "ok": false, "reason": "write-failed" })
        }
    }
}

/// Largest JSON file accepted by the import dialogs: a user-picked file is
/// untrusted, and the whole file is read into memory + parsed as one value.
const MAX_IMPORT_JSON_BYTES: u64 = 5 * 1024 * 1024;

/// Reads an imported JSON file only when it is a small regular file.
fn read_import_json(path: &str) -> Result<String, &'static str> {
    let meta = std::fs::metadata(path).map_err(|_| "invalid-json")?;
    if !meta.is_file() || meta.len() > MAX_IMPORT_JSON_BYTES {
        return Err("too-large");
    }
    std::fs::read_to_string(path).map_err(|_| "invalid-json")
}

/// Imports skills from a JSON file and merges them into `customSkills`
/// (same id replaces, same name is skipped so importing twice doesn't
/// duplicate). Emits `settings:changed` like `settings_set`.
#[tauri::command]
async fn skills_import_json(app: AppHandle) -> serde_json::Value {
    let filter = "JSON\0*.json\0\0";
    let Some(path) = pick_file_async(&app, "Impor Skill Library (JSON)", filter, "", false).await else {
        return serde_json::json!({ "ok": false, "reason": "canceled" });
    };
    let text = match read_import_json(&path) {
        Ok(text) => text,
        Err(reason) => return serde_json::json!({ "ok": false, "reason": reason }),
    };
    let parsed: serde_json::Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(_) => return serde_json::json!({ "ok": false, "reason": "invalid-json" }),
    };
    let incoming = match normalize_imported_skills(&parsed) {
        Ok(skills) => skills,
        Err(err) => return serde_json::json!({ "ok": false, "reason": err }),
    };
    let mut merged = app
        .state::<Settings>()
        .0
        .lock()
        .expect("settings poisoned")
        .get()
        .custom_skills;
    let mut added = 0usize;
    for skill in incoming {
        // Replacing an entry that already had this id (or a duplicate id
        // inside the same file) is an update, not a new skill: counting it
        // made "N skill diimpor" overstate what was actually added.
        if let Some(slot) = merged.iter_mut().find(|s| s.id == skill.id) {
            *slot = skill;
            continue;
        }
        if merged.iter().any(|s| s.name.eq_ignore_ascii_case(&skill.name)) {
            continue;
        }
        merged.push(skill);
        added += 1;
    }
    let next = match app
        .state::<Settings>()
        .0
        .lock()
        .expect("settings poisoned")
        .update(SettingsPatch { custom_skills: Some(merged), ..Default::default() })
    {
        Ok(next) => next,
        Err(err) => return serde_json::json!({ "ok": false, "reason": err.to_string() }),
    };
    let _ = app.emit("settings:changed", next);
    serde_json::json!({ "ok": true, "path": path, "added": added })
}

/// JSON import: merged into the pool, entries arrive free and unprobed.
#[tauri::command]
async fn proxies_import_json(app: AppHandle) -> serde_json::Value {
    let filter = "JSON\0*.json\0\0";
    let Some(path) = pick_file_async(&app, "Import proxy pool (JSON)", filter, "", false).await else {
        return serde_json::json!({ "ok": false, "reason": "canceled" });
    };
    let text = match read_import_json(&path) {
        Ok(text) => text,
        Err(reason) => return serde_json::json!({ "ok": false, "reason": reason }),
    };
    let parsed: serde_json::Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(_) => return serde_json::json!({ "ok": false, "reason": "invalid-json" }),
    };
    let result = {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        match pool.import_json(&parsed) {
            Ok(report) => report,
            Err(err) => return serde_json::json!({ "ok": false, "reason": err.to_string() }),
        }
    };
    serde_json::json!({ "ok": true, "path": path, "result": result })
}
// ---------------------------------------------------------------------------
// Backup & restore (encrypted .musecorebackup)
// ---------------------------------------------------------------------------

/// Data dir resolved from the app handle (`%APPDATA%\id.noobicore.musecore`).
#[tauri::command]
fn quota_meter() -> Vec<meter::MeterEntry> {
    meter::snapshot()
}

#[tauri::command]
fn quota_meter_set(label: String, quota_bytes: u64, reset_day: String) -> Vec<meter::MeterEntry> {
    meter::set_quota(&label, quota_bytes, &reset_day);
    meter::snapshot()
}

#[tauri::command]
fn quota_meter_reset(label: String) -> Vec<meter::MeterEntry> {
    meter::reset_cycle(&label);
    meter::snapshot()
}

/// Kelompok kuota Webshare (fork): daftar tanpa API key.
#[tauri::command]
fn quota_groups() -> Vec<quota_groups::GroupView> {
    quota_groups::list()
}

fn emit_pool(app: &AppHandle) {
    let proxies = app.state::<Proxies>();
    let pool = proxies.0.lock().expect("proxy store poisoned");
    for view in pool.list_view() {
        let _ = app.emit("pool:entry-changed", view);
    }
}

/// Sinkron proxy kelompok ke pool; konflik/gagal dicatat ke kelompok,
/// data resmi terakhir tetap tampil (degraded).
fn sync_group_pool(
    app: &AppHandle,
    sync: Option<(String, Vec<proxies::GroupProxyInput>)>,
    groups: Vec<quota_groups::GroupView>,
) -> Vec<quota_groups::GroupView> {
    let Some((group_id, inputs)) = sync else {
        return groups;
    };
    let result = {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        pool.apply_group_import(&group_id, &inputs)
    };
    match result {
        Ok(_) => {
            emit_pool(app);
            groups
        }
        Err(e) => quota_groups::mark_error(&group_id, format!("sinkron proxy kelompok gagal: {e}")),
    }
}

/// Tambah kelompok transaksional: fetch+validasi semua data dulu, impor
/// 10 proxy ke pool (adopsi entri manual), baru simpan kelompok. Gagal di
/// tahap mana pun = tidak ada yang tersimpan (pool di-rollback).
#[tauri::command]
async fn quota_group_add(
    app: AppHandle,
    name: String,
    api_key: String,
) -> Result<Vec<quota_groups::GroupView>, String> {
    let prepared = tokio::task::spawn_blocking(move || quota_groups::prepare_add(&name, &api_key))
        .await
        .map_err(|e| e.to_string())??;
    let group_id = prepared.group_id().to_string();
    let snapshot = {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        let snapshot = pool.snapshot_entries();
        if let Err(e) = pool.apply_group_import(&group_id, &prepared.proxies) {
            let _ = pool.restore_entries(snapshot);
            return Err(e);
        }
        snapshot
    };
    match quota_groups::commit_add(prepared) {
        Ok(groups) => {
            emit_pool(&app);
            Ok(groups)
        }
        Err(e) => {
            let proxies = app.state::<Proxies>();
            let mut pool = proxies.0.lock().expect("proxy store poisoned");
            let _ = pool.restore_entries(snapshot);
            Err(e)
        }
    }
}

#[tauri::command]
async fn quota_group_refresh(
    app: AppHandle,
    id: String,
    force: Option<bool>,
) -> Result<Vec<quota_groups::GroupView>, String> {
    let outcome = tokio::task::spawn_blocking(move || quota_groups::refresh(&id, force.unwrap_or(true)))
        .await
        .map_err(|e| e.to_string())??;
    Ok(sync_group_pool(&app, outcome.sync, outcome.groups))
}

#[tauri::command]
async fn quota_group_rekey(
    app: AppHandle,
    id: String,
    api_key: String,
) -> Result<Vec<quota_groups::GroupView>, String> {
    let outcome = tokio::task::spawn_blocking(move || quota_groups::rekey(&id, &api_key))
        .await
        .map_err(|e| e.to_string())??;
    Ok(sync_group_pool(&app, outcome.sync, outcome.groups))
}

#[tauri::command]
fn quota_group_rename(id: String, name: String) -> Result<Vec<quota_groups::GroupView>, String> {
    quota_groups::rename(&id, &name)
}

#[tauri::command]
fn quota_group_remove(app: AppHandle, id: String) -> Vec<quota_groups::GroupView> {
    {
        let proxies = app.state::<Proxies>();
        let mut pool = proxies.0.lock().expect("proxy store poisoned");
        let _ = pool.clear_group(&id);
    }
    emit_pool(&app);
    quota_groups::remove(&id)
}

/// Kunci akun ke kelompok ini sekali klik: pilih proxy kosong otomatis dan
/// tampilkan yang terpilih. Semua terpakai = kembalikan kandidat agar UI
/// meminta pilihan eksplisit (timpa/pakai bersama), tidak menimpa diam-diam.
/// `mode`: "auto" | "overwrite" | "share" (dua terakhir wajib proxy_id).
#[tauri::command]
async fn quota_group_lock_account(
    app: AppHandle,
    group_id: String,
    account_id: String,
    mode: String,
    proxy_id: Option<String>,
) -> Result<serde_json::Value, String> {
    let entries = {
        let proxies = app.state::<Proxies>();
        let pool = proxies.0.lock().expect("proxy store poisoned");
        pool.group_entries(&group_id)
            .into_iter()
            .filter(|e| !e.group_stale)
            .collect::<Vec<_>>()
    };
    if entries.is_empty() {
        return Ok(serde_json::json!({ "ok": false, "reason": "no-proxy" }));
    }
    let describe = |e: &proxies::ProxyEntry| {
        serde_json::json!({
            "proxyId": e.id, "host": e.host, "port": e.port,
            "lockAt": e.lock_at, "dipakaiOleh": e.dipakai_oleh,
        })
    };
    match mode.as_str() {
        "auto" => {
            let free = {
                let proxies = app.state::<Proxies>();
                let pool = proxies.0.lock().expect("proxy store poisoned");
                entries
                    .iter()
                    .find(|e| pool.available_for(&e.id, &account_id))
                    .cloned()
            };
            let Some(entry) = free else {
                return Ok(serde_json::json!({
                    "ok": false, "reason": "all-used",
                    "candidates": entries.iter().map(describe).collect::<Vec<_>>(),
                }));
            };
            let mut result =
                accounts_change_proxy(app.clone(), account_id, Some(entry.id.clone()), true).await?;
            if let Some(obj) = result.as_object_mut() {
                obj.insert("proxy".into(), describe(&entry));
            }
            Ok(result)
        }
        "overwrite" | "share" => {
            let Some(proxy_id) = proxy_id else {
                return Ok(serde_json::json!({ "ok": false, "reason": "missing-proxy" }));
            };
            let Some(entry) = entries.iter().find(|e| e.id == proxy_id).cloned() else {
                return Ok(serde_json::json!({ "ok": false, "reason": "missing-proxy" }));
            };
            let released = {
                let proxies = app.state::<Proxies>();
                let mut pool = proxies.0.lock().expect("proxy store poisoned");
                pool.release_entry_others(&proxy_id, &account_id)
                    .map_err(|e| e.to_string())?
            };
            if mode == "overwrite" {
                // Akun lain kehilangan proxy ini secara eksplisit.
                let accounts = app.state::<Accounts>();
                let mut store = accounts.0.lock().expect("account store poisoned");
                for other in &released {
                    if store.get(other).is_some_and(|a| a.proxy_id.as_deref() == Some(&proxy_id)) {
                        let _ = store.update(
                            other,
                            AccountPatch { proxy_id: Some(None), ..Default::default() },
                        );
                    }
                }
                drop(store);
                notify_list_changed(&app);
            }
            let mut result =
                accounts_change_proxy(app.clone(), account_id, Some(proxy_id.clone()), true).await?;
            let ok = result.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
            if mode == "share" {
                // Kembalikan pemakai lain apa pun hasilnya: pakai bersama
                // tidak mencabut proxy dari akun lain.
                let proxies = app.state::<Proxies>();
                let mut pool = proxies.0.lock().expect("proxy store poisoned");
                let _ = pool.restore_entry_sharers(&proxy_id, &released);
                drop(pool);
                emit_pool(&app);
            }
            if let Some(obj) = result.as_object_mut() {
                obj.insert("proxy".into(), describe(&entry));
                obj.insert("shared".into(), serde_json::json!(mode == "share" && ok));
            }
            Ok(result)
        }
        _ => Ok(serde_json::json!({ "ok": false, "reason": "bad-mode" })),
    }
}

fn app_data_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

/// The shared file dialog defaults to `.json`; make sure a backup path always
/// ends in `.musecorebackup`.
fn ensure_extension(path: &str, ext: &str) -> String {
    let suffix = format!(".{ext}");
    if path.to_ascii_lowercase().ends_with(&suffix) {
        path.to_string()
    } else {
        format!("{path}{suffix}")
    }
}

/// Writes the encrypted backup to a file the user picks. `ok: false` with
/// `reason: "canceled"` when the save dialog was closed.
#[tauri::command]
async fn backup_create(app: AppHandle, password: String) -> serde_json::Value {
    if password.chars().count() < backup::MIN_PASSWORD_LEN {
        return serde_json::json!({ "ok": false, "reason": format!("Password minimal {} karakter.", backup::MIN_PASSWORD_LEN) });
    }
    let data_dir = match app_data_dir(&app) {
        Ok(dir) => dir,
        Err(err) => return serde_json::json!({ "ok": false, "reason": err }),
    };
    let default_name = backup::default_file_name();
    let filter = "Backup Musecore\0*.musecorebackup\0Semua file\0*\0\0";
    let Some(path) = pick_file_async(&app, "Buat backup Musecore", filter, &default_name, true).await else {
        return serde_json::json!({ "ok": false, "reason": "canceled" });
    };
    let path = ensure_extension(&path, backup::EXTENSION);
    let payload = {
        let accounts = app.state::<Accounts>();
        let proxies = app.state::<Proxies>();
        let vps = app.state::<Vps>();
        let settings = app.state::<Settings>();
        let accounts = accounts.0.lock().expect("account store poisoned");
        let pool = proxies.0.lock().expect("proxy store poisoned");
        let vps = vps.0.lock().expect("vps store poisoned");
        let settings = settings.0.lock().expect("settings poisoned");
        backup::build_payload(
            &data_dir,
            &accounts,
            &pool,
            &vps,
            &settings,
            env!("CARGO_PKG_VERSION"),
        )
    };
    let payload = match payload {
        Ok(p) => p,
        Err(err) => return serde_json::json!({ "ok": false, "reason": err }),
    };
    let summary = backup::summary_of(&payload);
    // PBKDF2 (600k iterations) + AES + writing the file are CPU/disk heavy:
    // keep them off the async runtime so the app stays responsive meanwhile.
    let write_path = path.clone();
    let written = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let bytes = backup::encrypt_backup(&password, &payload)?;
        std::fs::write(&write_path, bytes).map_err(|err| {
            eprintln!("[musecore] backup gagal ditulis: {err}");
            format!("gagal menulis file: {err}")
        })
    })
    .await;
    match written {
        Ok(Ok(())) => {}
        Ok(Err(err)) => return serde_json::json!({ "ok": false, "reason": err }),
        Err(err) => return serde_json::json!({ "ok": false, "reason": format!("backup gagal: {err}") }),
    }
    serde_json::json!({ "ok": true, "path": path, "summary": summary })
}

/// Opens the native picker for a backup file and validates its header before
/// the UI asks for the password. `ok: true` carries the chosen path + info;
/// `ok: false, reason: "canceled"` when the dialog was closed.
#[tauri::command]
async fn backup_pick_restore_file(app: AppHandle) -> serde_json::Value {
    let filter = "Backup Musecore\0*.musecorebackup\0Semua file\0*\0\0";
    let Some(path) = pick_file_async(&app, "Pulihkan dari backup Musecore", filter, "", false).await else {
        return serde_json::json!({ "ok": false, "reason": "canceled" });
    };
    let read_path = path.clone();
    let inspected = tokio::task::spawn_blocking(move || -> Result<backup::BackupFileInfo, String> {
        let meta = std::fs::metadata(&read_path)
            .map_err(|err| format!("gagal membaca file: {err}"))?;
        if meta.len() > backup::MAX_BACKUP_FILE_BYTES {
            return Err("File backup terlalu besar.".into());
        }
        let bytes = std::fs::read(&read_path)
            .map_err(|err| format!("gagal membaca file: {err}"))?;
        backup::inspect_file(&bytes)
    })
    .await;
    let info = match inspected {
        Ok(Ok(info)) => info,
        Ok(Err(err)) => return serde_json::json!({ "ok": false, "reason": err }),
        Err(err) => return serde_json::json!({ "ok": false, "reason": format!("gagal membaca file: {err}") }),
    };
    let file_name = std::path::Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    serde_json::json!({
        "ok": true,
        "path": path,
        "fileName": file_name,
        "createdAt": info.created_at,
        "version": info.version,
    })
}

/// Reads + decrypts the backup file picked earlier, then writes it into the
/// data dir (saving an undo snapshot first) and reloads every store in place.
#[tauri::command]
async fn backup_restore(app: AppHandle, path: String, password: String) -> serde_json::Value {
    if !path.to_ascii_lowercase().ends_with(&format!(".{}", backup::EXTENSION)) {
        return serde_json::json!({ "ok": false, "reason": "File ini bukan backup MuseRoom." });
    }
    let data_dir = match app_data_dir(&app) {
        Ok(dir) => dir,
        Err(err) => return serde_json::json!({ "ok": false, "reason": err }),
    };
    let read_path = path.clone();
    let decrypted = tokio::task::spawn_blocking(move || -> Result<backup::BackupPayload, String> {
        let meta = std::fs::metadata(&read_path)
            .map_err(|err| format!("gagal membaca file: {err}"))?;
        if meta.len() > backup::MAX_BACKUP_FILE_BYTES {
            return Err("File backup terlalu besar.".into());
        }
        let bytes = std::fs::read(&read_path)
            .map_err(|err| format!("gagal membaca file: {err}"))?;
        backup::decrypt_backup(&password, &bytes)
    })
    .await;
    let payload = match decrypted {
        Ok(Ok(payload)) => payload,
        Ok(Err(err)) => return serde_json::json!({ "ok": false, "reason": err }),
        Err(err) => return serde_json::json!({ "ok": false, "reason": format!("gagal membaca file: {err}") }),
    };
    // Stop running tunnels/views before touching the data files: an active
    // monitor or tunnel would otherwise write its old state back over the
    // restored files.
    stop_for_restore(&app).await;
    let write_dir = data_dir.clone();
    let written = tokio::task::spawn_blocking(move || -> Result<backup::BackupSummary, String> {
        backup::snapshot_undo(&write_dir)?;
        backup::write_payload(&write_dir, &payload)
    })
    .await;
    let summary = match written {
        Ok(Ok(summary)) => summary,
        Ok(Err(err)) => return serde_json::json!({ "ok": false, "reason": err }),
        Err(err) => return serde_json::json!({ "ok": false, "reason": format!("restore gagal: {err}") }),
    };
    if let Err(err) = reload_after_restore(&app).await {
        return serde_json::json!({ "ok": false, "reason": err });
    }
    serde_json::json!({ "ok": true, "summary": summary })
}

/// Reverts the last restore from `backup-undo/` and reloads every store.
#[tauri::command]
async fn backup_undo(app: AppHandle) -> serde_json::Value {
    let data_dir = match app_data_dir(&app) {
        Ok(dir) => dir,
        Err(err) => return serde_json::json!({ "ok": false, "reason": err }),
    };
    if !backup::undo_available(&data_dir) {
        return serde_json::json!({ "ok": false, "reason": "Tidak ada restore terakhir yang bisa dibatalkan." });
    }
    stop_for_restore(&app).await;
    let undo_dir = data_dir.clone();
    let undone = tokio::task::spawn_blocking(move || backup::apply_undo(&undo_dir)).await;
    match undone {
        Ok(Ok(())) => {}
        Ok(Err(err)) => return serde_json::json!({ "ok": false, "reason": err }),
        Err(err) => return serde_json::json!({ "ok": false, "reason": format!("undo gagal: {err}") }),
    }
    if let Err(err) = reload_after_restore(&app).await {
        return serde_json::json!({ "ok": false, "reason": err });
    }
    serde_json::json!({ "ok": true })
}

/// True when a restore left an undo snapshot behind.
#[tauri::command]
fn backup_undo_status(app: AppHandle) -> bool {
    app_data_dir(&app)
        .map(|dir| backup::undo_available(&dir))
        .unwrap_or(false)
}

/// Ekspor cadangan seragam HP<->PC (.mrbak, format Android).
#[tauri::command]
async fn backup_create_mrbak(app: AppHandle, password: String) -> serde_json::Value {
    if password.chars().count() < backup::MIN_PASSWORD_LEN {
        return serde_json::json!({ "ok": false, "reason": format!("Password minimal {} karakter.", backup::MIN_PASSWORD_LEN) });
    }
    let data_dir = match app_data_dir(&app) {
        Ok(dir) => dir,
        Err(err) => return serde_json::json!({ "ok": false, "reason": err }),
    };
    let default_name = backup::mrbak_default_file_name();
    let filter = "Cadangan MuseRoom\0*.mrbak\0Semua file\0*\0\0";
    let Some(path) = pick_file_async(&app, "Ekspor cadangan MuseRoom (.mrbak)", filter, &default_name, true).await else {
        return serde_json::json!({ "ok": false, "reason": "canceled" });
    };
    let path = ensure_extension(&path, backup::MRBAK_EXTENSION);
    let payload = {
        let accounts = app.state::<Accounts>();
        let proxies = app.state::<Proxies>();
        let vps = app.state::<Vps>();
        let settings = app.state::<Settings>();
        let accounts = accounts.0.lock().expect("account store poisoned");
        let pool = proxies.0.lock().expect("proxy store poisoned");
        let vps = vps.0.lock().expect("vps store poisoned");
        let settings = settings.0.lock().expect("settings poisoned");
        backup::build_mrbak_payload(&data_dir, &accounts, &pool, &vps, &settings, env!("CARGO_PKG_VERSION"))
    };
    let payload = match payload {
        Ok(p) => p,
        Err(err) => return serde_json::json!({ "ok": false, "reason": err }),
    };
    let summary = backup::mrbak_summary(&payload);
    let write_path = path.clone();
    let written = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let bytes = backup::encrypt_mrbak(&password, &payload)?;
        std::fs::write(&write_path, bytes).map_err(|err| format!("gagal menulis file: {err}"))
    })
    .await;
    match written {
        Ok(Ok(())) => serde_json::json!({ "ok": true, "path": path, "summary": summary }),
        Ok(Err(err)) => serde_json::json!({ "ok": false, "reason": err }),
        Err(err) => serde_json::json!({ "ok": false, "reason": format!("ekspor gagal: {err}") }),
    }
}

/// Pilih berkas .mrbak + cek envelope tanpa password.
#[tauri::command]
async fn backup_pick_mrbak_file(app: AppHandle) -> serde_json::Value {
    let filter = "Cadangan MuseRoom\0*.mrbak\0Semua file\0*\0\0";
    let Some(path) = pick_file_async(&app, "Impor cadangan MuseRoom (.mrbak)", filter, "", false).await else {
        return serde_json::json!({ "ok": false, "reason": "canceled" });
    };
    let read_path = path.clone();
    let inspected = tokio::task::spawn_blocking(move || -> Result<backup::BackupFileInfo, String> {
        let meta = std::fs::metadata(&read_path).map_err(|err| format!("gagal membaca file: {err}"))?;
        if meta.len() > backup::MAX_MRBAK_BYTES {
            return Err("Berkas terlalu besar, bukan cadangan MuseRoom.".into());
        }
        let bytes = std::fs::read(&read_path).map_err(|err| format!("gagal membaca file: {err}"))?;
        backup::inspect_mrbak(&bytes)
    })
    .await;
    match inspected {
        Ok(Ok(_)) => {}
        Ok(Err(err)) => return serde_json::json!({ "ok": false, "reason": err }),
        Err(err) => return serde_json::json!({ "ok": false, "reason": format!("gagal membaca file: {err}") }),
    }
    let file_name = std::path::Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    serde_json::json!({ "ok": true, "path": path, "fileName": file_name, "createdAt": "", "version": 1 })
}

/// Impor .mrbak: gabung (bawaan) atau ganti semua. Undo snapshot dulu.
#[tauri::command]
async fn backup_import_mrbak(app: AppHandle, path: String, password: String, replace: bool) -> serde_json::Value {
    if !path.to_ascii_lowercase().ends_with(&format!(".{}", backup::MRBAK_EXTENSION)) {
        return serde_json::json!({ "ok": false, "reason": "Berkas ini bukan cadangan MuseRoom (.mrbak)." });
    }
    let data_dir = match app_data_dir(&app) {
        Ok(dir) => dir,
        Err(err) => return serde_json::json!({ "ok": false, "reason": err }),
    };
    let read_path = path.clone();
    let decrypted = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
        let meta = std::fs::metadata(&read_path).map_err(|err| format!("gagal membaca file: {err}"))?;
        if meta.len() > backup::MAX_MRBAK_BYTES {
            return Err("Berkas terlalu besar, bukan cadangan MuseRoom.".into());
        }
        let bytes = std::fs::read(&read_path).map_err(|err| format!("gagal membaca file: {err}"))?;
        backup::decrypt_mrbak(&password, &bytes)
    })
    .await;
    let payload = match decrypted {
        Ok(Ok(payload)) => payload,
        Ok(Err(err)) => return serde_json::json!({ "ok": false, "reason": err }),
        Err(err) => return serde_json::json!({ "ok": false, "reason": format!("gagal membaca file: {err}") }),
    };
    stop_for_restore(&app).await;
    let write_dir = data_dir.clone();
    let written = tokio::task::spawn_blocking(move || -> Result<backup::BackupSummary, String> {
        backup::snapshot_undo(&write_dir)?;
        backup::apply_mrbak(&write_dir, &payload, replace)
    })
    .await;
    let summary = match written {
        Ok(Ok(summary)) => summary,
        Ok(Err(err)) => return serde_json::json!({ "ok": false, "reason": err }),
        Err(err) => return serde_json::json!({ "ok": false, "reason": format!("impor gagal: {err}") }),
    };
    quota_groups::init(&data_dir);
    if let Err(err) = reload_after_restore(&app).await {
        return serde_json::json!({ "ok": false, "reason": err });
    }
    serde_json::json!({ "ok": true, "summary": summary })
}

/// Cek update: rilis GitHub terbaru repo MuseRoom, tanpa mengirim data apa pun.
#[tauri::command]
async fn check_update() -> serde_json::Value {
    let current = env!("CARGO_PKG_VERSION");
    let reply = tokio::task::spawn_blocking(|| {
        webshare::https_get_token(
            "https://api.github.com/repos/kukuhsubektiabdullatif/muse-core/releases/latest",
            "",
        )
    })
    .await;
    let reply = match reply {
        Ok(Ok(r)) => r,
        Ok(Err(err)) => return serde_json::json!({ "ok": false, "current": current, "reason": err }),
        Err(err) => return serde_json::json!({ "ok": false, "current": current, "reason": format!("cek update gagal: {err}") }),
    };
    if reply.status == 404 {
        return serde_json::json!({ "ok": true, "current": current, "latest": null, "updateAvailable": false });
    }
    if reply.status != 200 {
        return serde_json::json!({ "ok": false, "current": current, "reason": format!("GitHub menjawab HTTP {}", reply.status) });
    }
    let body: serde_json::Value = match serde_json::from_str(&reply.body) {
        Ok(v) => v,
        Err(_) => return serde_json::json!({ "ok": false, "current": current, "reason": "Jawaban GitHub tidak terbaca." }),
    };
    let tag = body.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim_start_matches('v').to_string();
    let url = body.get("html_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let newer = version_newer(&tag, current);
    serde_json::json!({ "ok": true, "current": current, "latest": tag, "url": url, "updateAvailable": newer })
}

fn version_newer(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.').map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect()
    };
    let (a, b) = (parse(latest), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Stops every tunnel, monitor view, account window and tab before the data
/// files are replaced.
async fn stop_for_restore(app: &AppHandle) {
    if let Some(tunnel) = app.try_state::<tunnel::Tunnel>() {
        let ids: Vec<String> = tunnel.0.all().into_iter().map(|(id, _)| id).collect();
        for id in ids {
            tunnel::disconnect_profile(app, &id).await;
        }
    }
    if let Some(monitor) = app.try_state::<monitor::Monitor>() {
        monitor.destroy_all(app);
    }
    // Close open Muse windows/tabs so no view stays bound to an account that
    // may no longer exist after the restore.
    let ids: Vec<String> = app
        .state::<Accounts>()
        .0
        .lock()
        .expect("account store poisoned")
        .list()
        .into_iter()
        .map(|a| a.id.clone())
        .collect();
    for id in ids {
        close_account_windows(app, &id).await;
        tabs::close_for_account_and_wait(app, &id).await;
    }
}

/// Reloads the JSON stores from disk in place and tells the UI to refresh
/// accounts, pool, VPS and settings.
async fn reload_after_restore(app: &AppHandle) -> Result<(), String> {
    let data_dir = app_data_dir(app)?;
    {
        let accounts = app.state::<Accounts>();
        *accounts.0.lock().expect("account store poisoned") = AccountStore::load(&data_dir);
    }
    {
        let proxies = app.state::<Proxies>();
        *proxies.0.lock().expect("proxy store poisoned") = ProxyStore::load(&data_dir);
    }
    {
        let vps = app.state::<Vps>();
        *vps.0.lock().expect("vps store poisoned") = vps::VpsStore::load(&data_dir);
    }
    {
        let settings = app.state::<Settings>();
        *settings.0.lock().expect("settings poisoned") = SettingsStore::load(&data_dir);
    }
    let settings = app.state::<Settings>().0.lock().expect("settings poisoned").get();
    if let Some(tabs) = app.try_state::<tabs::Tabs>() {
        tabs.set_sidebar_width(app, !settings.sidebar_hidden);
    }
    tray::refresh(app);
    let _ = app.emit("settings:changed", settings);
    let vps_view = app.state::<Vps>().0.lock().expect("vps store poisoned").view();
    let _ = app.emit("vps:state-changed", &vps_view);
    let pool_views = app.state::<Proxies>().0.lock().expect("proxy store poisoned").list_view();
    let _ = app.emit("pool:replaced", &pool_views);
    notify_list_changed(app);
    Ok(())
}

#[tauri::command]
async fn proxies_probe_one(app: AppHandle, id: String) {
    probe_one(&app, id).await;
}

#[tauri::command]
async fn proxies_probe_all(app: AppHandle) {
    let ids: Vec<String> = {
        let proxies = app.state::<Proxies>();
        let pool = proxies.0.lock().expect("proxy store poisoned");
        pool.list_view().into_iter().map(|v| v.id).collect()
    };
    probe_many(&app, ids).await;
}

/// Cancels a running probe batch (remaining entries keep their status).
#[tauri::command]
fn proxies_probe_cancel(app: AppHandle) {
    app.state::<ProbeState>().cancelled.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
fn proxies_probe_status(app: AppHandle) -> ProbeStatus {
    probe_status(&app)
}
// ---------------------------------------------------------------------------
// VPS profiles
// ---------------------------------------------------------------------------

#[tauri::command]
fn vps_list(vps: State<'_, Vps>) -> vps::VpsStateView {
    vps.0.lock().expect("vps store poisoned").view()
}

/// Creates or updates a profile; a non-empty `secret` replaces the stored
/// password (the returned view only says `hasSecret`).
#[tauri::command]
fn vps_save(app: AppHandle, vps: State<'_, Vps>, profile: vps::VpsInput, secret: Option<String>) -> Result<vps::VpsStateView, String> {
    let id_before = profile.id.clone();
    let view = vps
        .0
        .lock()
        .expect("vps store poisoned")
        .save_profile(&profile, secret.as_deref())?;
    // The profile's country is a default timezone for the accounts bound to it
    // (new profiles have no bound accounts yet; updates may change it).
    if let Some(id) = id_before.filter(|id| !id.trim().is_empty()) {
        timezone::apply_accounts_for_vps(&app, &id);
    }
    Ok(view)
}

#[tauri::command]
async fn vps_delete(app: AppHandle, id: String) -> Result<vps::VpsStateView, String> {
    // Refused while an account still uses/locks it or while its tunnel runs.
    let active = app
        .try_state::<tunnel::Tunnel>()
        .map(|t| {
            let s = t.0.status_of(&id);
            matches!(s.state, tunnel::State::Connecting | tunnel::State::Online)
        })
        .unwrap_or(false);
    if active {
        return Err("Putuskan tunnel VPS ini dulu sebelum menghapus profilnya.".into());
    }
    app.state::<Vps>().0.lock().expect("vps store poisoned").delete(&id)
}

#[tauri::command]
fn vps_select(vps: State<'_, Vps>, id: Option<String>) -> Result<vps::VpsStateView, String> {
    vps.0.lock().expect("vps store poisoned").select(id.as_deref())
}

#[tauri::command]
async fn vps_set_required(app: AppHandle, vps: State<'_, Vps>, enabled: bool) -> Result<vps::VpsStateView, String> {
    let before = vps.0.lock().expect("vps store poisoned").required();
    let view = vps.0.lock().expect("vps store poisoned").set_required(enabled)?;
    if before != enabled && app.try_state::<tabs::Tabs>().is_some() {
        // Turning "Wajib lewat VPS" on/off blocks or reopens the views of
        // accounts bound to an offline VPS profile.
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _guard = crate::route::lock_route().await;
            crate::reopen_all_for_route(&app).await;
        });
    }
    Ok(view)
}

#[tauri::command]
fn vps_set_auto_connect(app: AppHandle, vps: State<'_, Vps>, enabled: bool) -> Result<vps::VpsStateView, String> {
    let view = vps.0.lock().expect("vps store poisoned").set_auto_connect(enabled)?;
    // Update every running tunnel's retry policy live.
    if let Some(tunnel) = app.try_state::<tunnel::Tunnel>() {
        for (_, runner) in tunnel.0.all() {
            runner.set_auto_retry(enabled);
        }
    }
    Ok(view)
}

/// Assigns a VPS profile to an account (shared unless the profile is locked
/// to it) or clears it with `vps_id: null`. Changes that account's route.
#[tauri::command]
async fn accounts_assign_vps(
    app: AppHandle,
    id: String,
    vps_id: Option<String>,
    lock: bool,
) -> Result<serde_json::Value, String> {
    let previous = {
        let accounts = app.state::<Accounts>();
        let store = accounts.0.lock().expect("account store poisoned");
        let Some(account) = store.get(&id) else {
            return Ok(serde_json::json!({ "ok": false, "reason": "missing" }));
        };
        account.vps_id.clone()
    };

    if let Some(vps_id) = vps_id.as_deref() {
        let state = app.state::<Vps>();
        let mut vps = state.0.lock().expect("vps store poisoned");
        if vps.get(vps_id).is_none() {
            return Ok(serde_json::json!({ "ok": false, "reason": "missing-vps" }));
        }
        if !vps.available_for(vps_id, &id) {
            return Ok(serde_json::json!({ "ok": false, "reason": "held" }));
        }
        // Moving the account away from its previous profile releases it there.
        vps.release_account_except(&id, Some(vps_id));
        if let Err(reason) = vps.assign(vps_id, &id, lock) {
            // A shared profile cannot be locked to one account while others
            // use it; keep the account bound without the exclusive lock.
            if reason == "shared" {
                vps.assign(vps_id, &id, false).map_err(|e| e.to_string())?;
            } else {
                return Err(reason);
            }
        }
    } else {
        let state = app.state::<Vps>();
        state.0.lock().expect("vps store poisoned").release_account(&id);
    }

    {
        let accounts = app.state::<Accounts>();
        accounts
            .0
            .lock()
            .expect("account store poisoned")
            .update(
                &id,
                AccountPatch { vps_id: Some(vps_id.clone()), ..Default::default() },
            )
            .map_err(|e| e.to_string())?;
    }
    notify_list_changed(&app);
    let _ = previous;
    reopen_on_new_route(&app, &id).await?;
    let live = {
        let accounts = app.state::<Accounts>();
        let found = accounts.0.lock().expect("account store poisoned").get(&id).cloned();
        found
    };
    let view = app.state::<Vps>().0.lock().expect("vps store poisoned").view();
    // The account's exit country (and with it the default timezone) may have
    // changed: update the live views in place.
    timezone::apply_account_views(&app, &id);
    Ok(serde_json::json!({ "ok": true, "account": live, "vps": view }))
}

/// Locks / unlocks a VPS profile in the VPS table (same rule as the pool:
/// locking needs a single holder; shared profiles must be released first).
#[tauri::command]
async fn vps_set_lock(app: AppHandle, id: String, lock: bool) -> Result<vps::VpsStateView, String> {
    let view = {
        let state = app.state::<Vps>();
        let mut store = state.0.lock().expect("vps store poisoned");
        store.set_lock(&id, lock)?
    };
    // Any account bound to this profile is reopened on the same route; no
    // route changed, so nothing else to do here.
    let _ = app;
    Ok(view)
}

#[tauri::command]
fn vps_clear_secret(vps: State<'_, Vps>, id: String) -> Result<vps::VpsStateView, String> {
    vps.0.lock().expect("vps store poisoned").clear_secret(&id)
}

/// Picks the SSH private key file for a profile (native open dialog).
#[tauri::command]
async fn vps_pick_key_file(app: AppHandle) -> Option<String> {
    pick_file_async(
        &app,
        "Pilih private key SSH",
        "Private key\0id_*;*.pem;*.key;*\0Semua file\0*\0\0",
        "",
        false,
    )
    .await
}

/// Picks a `.txt` / `.conf` VLESS or VMess link file and saves (or updates)
/// the profile directly in Rust so the secret never crosses IPC to the UI.
#[tauri::command]
async fn vps_import_link_file(
    app: AppHandle,
    vps: State<'_, Vps>,
    mode: vps::VpsMode,
    id: Option<String>,
    name: Option<String>,
    negara: Option<String>,
    local_port: Option<u16>,
) -> Result<Option<vps::VpsStateView>, String> {
    if !mode.is_xray() {
        return Err("mode ini bukan VLESS/VMess".into());
    }
    let title = format!("Pilih file tautan {}", mode.label());
    let Some(path) = pick_file_async(
        &app,
        &title,
        "File teks (*.txt;*.conf)\0*.txt;*.conf\0Semua file\0*\0\0",
        "",
        false,
    )
    .await
    else {
        return Ok(None);
    };
    let meta = std::fs::metadata(&path).map_err(|e| format!("gagal membaca file: {e}"))?;
    if meta.len() > xray::MAX_LINK_LEN as u64 {
        return Err("file konfigurasi terlalu besar".into());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("gagal membaca file: {e}"))?;
    let id_before = id.clone().filter(|s| !s.trim().is_empty());
    let input = vps::VpsInput {
        id: id_before.clone(),
        name: name.unwrap_or_default(),
        mode,
        local_port: local_port.unwrap_or(0),
        negara: negara.unwrap_or_default(),
        ..vps::VpsInput::default()
    };
    let view = vps
        .0
        .lock()
        .expect("vps store poisoned")
        .save_profile(&input, Some(&text))?;
    if let Some(id) = id_before {
        timezone::apply_accounts_for_vps(&app, &id);
    }
    Ok(Some(view))
}

/// Connects the selected profile (or the given `id`). Returns the new status.
#[tauri::command]
async fn vps_connect(app: AppHandle, id: Option<String>) -> Result<tunnel::TunnelStatus, String> {
    let (profile, secret) = {
        let state = app.state::<Vps>();
        let mut store = state.0.lock().expect("vps store poisoned");
        let profile = match id.as_deref().filter(|id| !id.is_empty()) {
            Some(id) => {
                let profile = store.get(id).cloned();
                if profile.is_some() {
                    // Connecting a specific profile makes it the selected one
                    // so auto-reconnect/restart targets the same profile.
                    let _ = store.select_id(id);
                }
                profile
            }
            None => store.selected_profile().cloned(),
        };
        let Some(profile) = profile else {
            return Err("pilih profil VPS terlebih dahulu".into());
        };
        let secret = store.secret(&profile.id);
        (profile, secret)
    };
    let status = tunnel::connect_manual(&app, &profile, secret).await;
    if status.state == tunnel::State::Error {
        return Err(status.error.clone().unwrap_or_else(|| "koneksi VPS gagal".into()));
    }
    Ok(status)
}

/// "Tes koneksi" from the VPS form: tries the SSH tunnel with the typed
/// host/user/password (password from the form, else the stored secret of the
/// edited profile) on a throwaway profile, so the stored profile is never
/// modified by a failed test.
#[tauri::command]
async fn vps_test_connect_draft(
    app: AppHandle,
    vps: State<'_, Vps>,
    profile: vps::VpsInput,
    secret: Option<String>,
) -> Result<tunnel::TunnelStatus, String> {
    if profile.mode != vps::VpsMode::Ssh && !profile.mode.is_xray() {
        return Err("mode ini tidak memakai tunnel SSH/Xray".into());
    }
    let stored = profile.id.as_deref().and_then(|id| {
        let store = vps.0.lock().ok()?;
        store.secret(id)
    });
    let pass = secret.filter(|s| !s.is_empty()).or(stored);
    let temp = vps::test_profile(&profile, pass.as_deref())?;
    let status = tunnel::connect_manual(&app, &temp, pass).await;
    // Xray binds its local SOCKS port before dialing the remote VLESS/VMess
    // server, so verify an actual outbound TCP connection through the tunnel
    // before tearing the temporary runner down.
    let mut xray_err: Option<String> = None;
    if profile.mode.is_xray() && status.state == tunnel::State::Online {
        if let Some(port) = status.port {
            let upstream = proxy::Upstream {
                kind: proxy::Kind::Socks5,
                host: "127.0.0.1".into(),
                port,
                username: None,
                password: None,
            };
            match tokio::time::timeout(
                std::time::Duration::from_secs(10),
                upstream.connect("ipinfo.io", 80),
            )
            .await
            {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => {
                    xray_err = Some(format!("koneksi lewat {} gagal: {e}", profile.mode.label()));
                }
                Err(_) => {
                    xray_err = Some(format!("server {} tidak menjawab (timeout)", profile.mode.label()));
                }
            }
        }
    }
    tunnel::disconnect_profile(&app, &temp.id).await;
    app.state::<tunnel::Tunnel>().0.remove(&temp.id);
    tunnel::cleanup_askpass(&app, &temp.id);
    if let Some(err) = xray_err {
        return Err(err);
    }
    if status.state == tunnel::State::Online {
        Ok(status)
    } else {
        Err(status
            .error
            .clone()
            .unwrap_or_else(|| "koneksi VPS gagal".into()))
    }
}

/// Disconnects one profile's tunnel (given `id`), or every tunnel when omitted.
#[tauri::command]
async fn vps_disconnect(app: AppHandle, id: Option<String>) {
    match id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => tunnel::disconnect_profile(&app, id).await,
        None => tunnel::disconnect(&app).await,
    }
}

#[tauri::command]
fn vps_status(app: AppHandle, id: Option<String>, vps: State<'_, Vps>) -> tunnel::TunnelStatus {
    let tunnel = app.state::<tunnel::Tunnel>();
    match id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => tunnel.0.status_of(id),
        None => {
            let selected = vps.0.lock().expect("vps store poisoned").selected().map(str::to_string);
            selected
                .map(|id| tunnel.0.status_of(&id))
                .unwrap_or_default()
        }
    }
}

/// Live statuses of every VPS profile (for the VPS table / per-account chips).
#[tauri::command]
fn vps_statuses(app: AppHandle) -> Vec<tunnel::TunnelStatus> {
    app.state::<tunnel::Tunnel>().0.statuses()
}

/// Reads the exit IP + country through the active tunnel port.
/// Impor Webshare (fitur #2): API key dipakai sekali untuk mengambil daftar
/// proxy + kredensial dari Webshare, lalu disimpan sebagai profil VPS mode
/// SOCKS5 (password disegel DPAPI). API key tidak pernah disimpan/di-emit.
#[tauri::command]
async fn vps_import_webshare(
    app: AppHandle,
    api_key: String,
    country: Option<String>,
) -> Result<vps::VpsStateView, String> {
    let existing_names: Vec<String> = {
        let state = app.state::<Vps>();
        let store = state.0.lock().expect("vps store poisoned");
        store.view().profiles.into_iter().map(|p| p.name).collect()
    };
    let country = country.unwrap_or_default();
    let imported = tokio::task::spawn_blocking(move || {
        webshare::fetch_profile(&api_key, &country, &existing_names)
    })
    .await
    .map_err(|e| format!("impor Webshare gagal: {e}"))??;
    let state = app.state::<Vps>();
    let view = state
        .0
        .lock()
        .expect("vps store poisoned")
        .save_profile(&imported.input, Some(&imported.secret))?;
    Ok(view)
}

#[tauri::command]
async fn vps_test_exit_ip(app: AppHandle, id: Option<String>, vps: State<'_, Vps>) -> Result<tunnel::ExitIpResult, String> {
    let tunnel = app.state::<tunnel::Tunnel>();
    let status = match id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => tunnel.0.status_of(id),
        None => {
            let selected = vps.0.lock().expect("vps store poisoned").selected().map(str::to_string);
            selected
                .map(|id| tunnel.0.status_of(&id))
                .unwrap_or_default()
        }
    };
    let port = status.socks_port().ok_or_else(|| "tunnel VPS belum tersambung".to_string())?;
    let result = tunnel::test_exit_ip(port).await;
    // "Tes IP keluar" also fills the profile country that drives the default
    // "world time" timezone of the accounts routed through it.
    if result.ok {
        if let (Some(profile_id), Some(country)) = (status.profile_id.as_deref(), result.country.as_deref()) {
            let updated = {
                let mut store = vps.0.lock().expect("vps store poisoned");
                store.set_detected_country(profile_id, country)
            };
            if let Ok(Some(view)) = updated {
                let _ = app.emit("vps:state-changed", &view);
                timezone::apply_accounts_for_vps(&app, profile_id);
            }
        }
    }
    Ok(result)
}

/// "Tes IP keluar" from the VPS form before/without a running tunnel: probes a
/// SOCKS5/HTTP profile directly using the values typed in the form (password
/// from the form, else the stored secret of the edited profile). SSH profiles
/// still need their tunnel online (the UI saves + connects first).
#[tauri::command]
async fn vps_test_exit_ip_draft(
    app: AppHandle,
    vps: State<'_, Vps>,
    profile: vps::VpsInput,
    secret: Option<String>,
) -> Result<tunnel::ExitIpResult, String> {
    if profile.mode == vps::VpsMode::Ssh {
        return Err("mode SSH: sambungkan tunnel dulu untuk membaca IP keluar".into());
    }
    if profile.mode.is_xray() {
        let stored = profile.id.as_deref().and_then(|id| {
            let store = vps.0.lock().ok()?;
            store.secret(id)
        });
        let pass = secret.filter(|s| !s.is_empty()).or(stored);
        let temp = vps::test_profile(&profile, pass.as_deref())?;
        let status = tunnel::connect_manual(&app, &temp, pass).await;
        let result = if let Some(port) = status.socks_port() {
            let local_socks = proxy::Upstream {
                kind: proxy::Kind::Socks5,
                host: "127.0.0.1".into(),
                port,
                username: None,
                password: None,
            };
            match tokio::time::timeout(
                std::time::Duration::from_secs(8),
                local_socks.connect("ipinfo.io", 80),
            )
            .await
            {
                Ok(Ok(_)) => {
                    // Inbound SOCKS Xray menjawab sukses sebelum server remote
                    // menerima; gagal di sini hampir selalu berarti kredensial
                    // tautan ditolak server.
                    let mut res = tunnel::test_exit_ip(port).await;
                    if !res.ok {
                        let fields = if profile.mode == vps::VpsMode::Vless {
                            "UUID, publicKey (pbk), shortId (sid), atau SNI"
                        } else {
                            "UUID, alterId, atau security/cipher"
                        };
                        res.error = Some(format!(
                            "server {} menolak koneksi: kemungkinan {fields} di tautan tidak cocok dengan config server",
                            profile.mode.label()
                        ));
                    }
                    res
                }
                Ok(Err(e)) => tunnel::ExitIpResult {
                    ok: false,
                    ip: None,
                    country: None,
                    error: Some(format!("koneksi lewat {} gagal: {e}", profile.mode.label())),
                },
                Err(_) => tunnel::ExitIpResult {
                    ok: false,
                    ip: None,
                    country: None,
                    error: Some(format!("server {} tidak menjawab (timeout)", profile.mode.label())),
                },
            }
        } else {
            tunnel::ExitIpResult {
                ok: false,
                ip: None,
                country: None,
                error: Some(
                    status
                        .error
                        .unwrap_or_else(|| format!("koneksi {} gagal", profile.mode.label())),
                ),
            }
        };
        tunnel::disconnect_profile(&app, &temp.id).await;
        app.state::<tunnel::Tunnel>().0.remove(&temp.id);
        if result.ok {
            if let (Some(id), Some(country)) = (
                profile.id.as_deref().filter(|id| !id.is_empty()),
                result.country.as_deref(),
            ) {
                let updated = {
                    let mut store = vps.0.lock().expect("vps store poisoned");
                    store.set_detected_country(id, country)
                };
                if let Ok(Some(view)) = updated {
                    let _ = app.emit("vps:state-changed", &view);
                    timezone::apply_accounts_for_vps(&app, id);
                }
            }
        }
        return Ok(result);
    }
    let host = profile.host.trim().to_string();
    if host.is_empty() || profile.port == 0 {
        return Err("host dan port wajib diisi".into());
    }
    let stored = profile.id.as_deref().and_then(|id| {
        let store = vps.0.lock().ok()?;
        store.secret(id)
    });
    let pass = secret.filter(|s| !s.is_empty()).or(stored);
    let kind = match profile.mode {
        vps::VpsMode::Socks => proxy::Kind::Socks5,
        _ => proxy::Kind::Http,
    };
    let upstream = proxy::Upstream {
        kind,
        host,
        port: profile.port,
        username: (!profile.user.trim().is_empty()).then(|| profile.user.trim().to_string()),
        password: pass,
    };
    // Quick reachability + auth check first: a wrong password or an
    // unreachable host fails fast with a clear message instead of waiting for
    // every lookup service to time out.
    let quick = std::time::Duration::from_secs(8);
    match tokio::time::timeout(quick, upstream.connect("ipinfo.io", 80)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => {
            return Ok(tunnel::ExitIpResult {
                ok: false,
                ip: None,
                country: None,
                error: Some(format!("koneksi ke proxy gagal: {e}")),
            });
        }
        Err(_) => {
            return Ok(tunnel::ExitIpResult {
                ok: false,
                ip: None,
                country: None,
                error: Some("proxy tidak menjawab (timeout)".into()),
            });
        }
    }
    // Bounded lookup so a proxy that accepts connections but never answers
    // still reports a failure in reasonable time.
    let info = match tokio::time::timeout(
        std::time::Duration::from_secs(25),
        proxies::exit_info_through(&upstream, true),
    )
    .await
    {
        Ok(info) => info,
        Err(_) => None,
    };
    let result = match info {
        Some(info) => tunnel::ExitIpResult {
            ok: true,
            ip: Some(info.ip),
            country: info.country,
            error: None,
        },
        None => tunnel::ExitIpResult {
            ok: false,
            ip: None,
            country: None,
            error: Some("tidak bisa membaca IP keluar lewat proxy ini".into()),
        },
    };
    // A saved profile also records the detected country (default timezone).
    if result.ok {
        if let (Some(id), Some(country)) = (
            profile.id.as_deref().filter(|id| !id.is_empty()),
            result.country.as_deref(),
        ) {
            let updated = {
                let mut store = vps.0.lock().expect("vps store poisoned");
                store.set_detected_country(id, country)
            };
            if let Ok(Some(view)) = updated {
                let _ = app.emit("vps:state-changed", &view);
                timezone::apply_accounts_for_vps(&app, id);
            }
        }
    }
    Ok(result)
}

/// Answers a pending SSH host-key prompt (`accept` = Masuk / Percaya).
/// A rejection stops that profile's tunnel (the profile is not trusted).
#[tauri::command]
fn vps_answer_hostkey(app: AppHandle, accept: bool, profile_id: Option<String>) -> Result<(), String> {
    tunnel::answer_hostkey(&app, profile_id.as_deref(), accept)
}

#[tauri::command]
fn vps_pending_hostkey(app: AppHandle) -> Option<tunnel::HostkeyPrompt> {
    tunnel::pending_prompts(&app).into_iter().next()
}

#[tauri::command]
fn vps_pending_hostkeys(app: AppHandle) -> Vec<tunnel::HostkeyPrompt> {
    tunnel::pending_prompts(&app)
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
    // Mirror Electron: sidebarHidden change triggers setSidebarVisible before
    // the renderer hears about the settings.
    if let Some(tabs) = app.try_state::<tabs::Tabs>() {
        tabs.set_sidebar_width(&app, !next.sidebar_hidden);
    }
    tray::refresh(&app);
    let _ = app.emit("settings:changed", next.clone());
    Ok(next)
}

#[cfg(windows)]
const AUTOSTART_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const AUTOSTART_NAME: &str = "Musecore";

/// Quotes the exe path for the `Run` registry value.
fn autostart_command(exe: &std::path::Path) -> String {
    format!("\"{}\"", exe.display())
}

#[cfg(windows)]
fn reg_run(args: &[&str]) -> Option<std::process::Output> {
    use std::os::windows::process::CommandExt;
    // No console flash when toggling from the settings dialog.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
}

/// Source of truth is the Windows `Run` key, so the toggle survives restarts
/// without changing `settings.json`.
///
/// The value must point at the exe that is running now: after an update/move
/// the old path no longer exists, and showing the toggle as "on" would be a
/// lie (and would launch nothing at login).
#[tauri::command]
fn autostart_get() -> bool {
    #[cfg(windows)]
    {
        let Some(out) = reg_run(&["query", AUTOSTART_KEY, "/v", AUTOSTART_NAME]) else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let expected = autostart_command(&exe);
        let stdout = String::from_utf8_lossy(&out.stdout);
        return stdout.lines().any(|line| {
            line.split_once("REG_SZ").is_some_and(|(_, value)| {
                value.trim().eq_ignore_ascii_case(&expected)
            })
        });
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[tauri::command]
fn autostart_set(enabled: bool) -> Result<bool, String> {
    #[cfg(windows)]
    {
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let value = autostart_command(&exe);
            let ok = reg_run(&[
                "add",
                AUTOSTART_KEY,
                "/v",
                AUTOSTART_NAME,
                "/t",
                "REG_SZ",
                "/d",
                &value,
                "/f",
            ])
            .is_some_and(|out| out.status.success());
            if !ok {
                return Err("gagal mengaktifkan autostart".into());
            }
        } else {
            // Missing value already means off.
            let _ = reg_run(&["delete", AUTOSTART_KEY, "/v", AUTOSTART_NAME, "/f"]);
        }
        Ok(autostart_get())
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Err("autostart hanya didukung di Windows".into())
    }
}

#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Quits the app (Electron `app:quit`); closing the main window only hides it
/// to the tray unless this ran first.
#[tauri::command]
fn app_quit(app: AppHandle) {
    tray::quit(&app);
}

/// Deletes profile folders of accounts that are no longer visible (Electron
/// startup `sweepOrphanPartitions`): nothing holds them at startup.
fn sweep_orphan_profiles(data_dir: &std::path::Path, keep: &[String]) {
    let sessions = data_dir.join("sessions");
    let Ok(entries) = std::fs::read_dir(&sessions) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if keep.iter().any(|p| p == &name) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

fn main() {
    // `ssh.exe` runs us as its askpass helper (OpenSSH passes the prompt as
    // the first argument, no flag); answer on stdout and exit without the GUI.
    if tunnel::is_askpass_invocation() {
        std::process::exit(tunnel::run_ssh_askpass());
    }
    tauri::Builder::default()
        // Must be registered first: launching the app again (e.g. desktop
        // shortcut while it is hidden in the tray) focuses the running
        // instance instead of spawning a second process/tunnel.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }))
        .invoke_handler(tauri::generate_handler![
            accounts_list,
            accounts_timezones,
            accounts_check_route,
            accounts_add,
            accounts_update,
            accounts_sleep,
            accounts_wake,
            accounts_remove,
            accounts_show,
            accounts_active,
            accounts_open,
            accounts_open_windows,
            accounts_open_ids,
            accounts_monitored,
            skill_send::skill_prefill,
            usage_refresh,
            quota_meter,
            quota_meter_set,
            quota_meter_reset,
            quota_groups,
            quota_group_add,
            quota_group_refresh,
            quota_group_remove,
            quota_group_rename,
            quota_group_rekey,
            quota_group_lock_account,
            accounts_close,
            accounts_connect,
            accounts_cancel,
            accounts_set_proxy,
            accounts_change_proxy,
            accounts_assign_vps,
            accounts_open_window,
            proxies_list,
            proxies_add,
            proxies_import,
            proxies_update,
            proxies_remove,
            proxies_reorder,
            proxies_probe_one,
            proxies_probe_all,
            proxies_probe_cancel,
            proxies_probe_status,
            proxies_export_json,
            proxies_import_json,
            skills_export_json,
            skills_import_json,
            backup_create,
            backup_pick_restore_file,
            backup_restore,
            backup_undo,
            backup_undo_status,
            backup_create_mrbak,
            backup_pick_mrbak_file,
            backup_import_mrbak,
            check_update,
            vps_list,
            vps_save,
            vps_delete,
            vps_select,
            vps_set_required,
            vps_set_auto_connect,
            vps_clear_secret,
            vps_pick_key_file,
            vps_import_link_file,
            vps_connect,
    vps_test_connect_draft,
            vps_disconnect,
            vps_status,
            vps_statuses,
            vps_set_lock,
            vps_import_webshare,
            vps_test_exit_ip,
            vps_test_exit_ip_draft,
            vps_answer_hostkey,
            vps_pending_hostkey,
            vps_pending_hostkeys,
            settings_get,
            settings_set,
            autostart_get,
            autostart_set,
            app_version,
            app_quit,
            app_open_external,
            tabs::tabs_open,
            tabs::tabs_new,
            tabs::tabs_activate,
            tabs::tabs_close,
            tabs::tabs_close_panel,
            tabs::tabs_close_account,
            tabs::tabs_duplicate,
            tabs::tabs_toggle_split,
            tabs::tabs_reorder,
            tabs::tabs_list,
            tabs::tabs_navigate,
            tabs::tabs_hide_views,
            tabs::tabs_set_chrome_width,
            tabs::tabs_go_back,
            tabs::tabs_go_forward,
            tabs::tabs_reload,
            tabs::tabs_toggle_site,
            tabs::tabs_load_url,
        ])
        .setup(move |app| {
            let data_dir = app.path().app_data_dir()?;
            println!("[musecore] data dir: {}", data_dir.display());
            meter::init(&data_dir);
            quota_groups::init(&data_dir);
            // The main window exists from the config and can load (and fire
            // page events) before this runs, so the state is registered up
            // front: the page can beat `setup`.
            let accounts_store = AccountStore::load(&data_dir);
            let mut proxies_store = ProxyStore::load(&data_dir);
            // Prune holds/locks pointing at accounts that no longer exist (or
            // are hidden unconfirmed leftovers), so freed proxies are offered.
            let live_ids: Vec<String> = accounts_store.list().into_iter().map(|a| a.id.clone()).collect();
            let _ = proxies_store.retain_accounts(&live_ids);
            let settings_store = SettingsStore::load(&data_dir);
            let mut vps_store = vps::VpsStore::load(&data_dir);
            // Prune VPS bindings/locks pointing at accounts that no longer exist.
            let _ = vps_store.retain_accounts(&live_ids);
            let sidebar_visible = !settings_store.get().sidebar_hidden;
            
            app.manage(Accounts(Mutex::new(accounts_store)));
            app.manage(Proxies(Mutex::new(proxies_store)));
            app.manage(Vps(Mutex::new(vps_store)));
            app.manage(Settings(Mutex::new(settings_store)));
            app.manage(ProbeState::default());
            app.manage(tunnel::Tunnel::default());
            app.manage(monitor::Monitor::default());
            app.manage(tray::TrayState::default());
            // `tabs.rs` looks the state up as `Tabs` (`try_state::<Tabs>`), the
            // same type must be registered here, not the wrapper struct.
            let tabs_state = tabs::Tabs::new();
            tabs_state.set_sidebar_width(app.handle(), sidebar_visible);
            app.manage(tabs_state);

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
            // Background monitor: hidden tabs for logged-in accounts not open.
            if let Some(monitor) = app.try_state::<monitor::Monitor>() {
                let state = monitor.inner().clone();
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    state.start(&handle);
                });
            }
            tray::init(app.handle());
            // Auto-connect VPS on startup (when "Sambungkan otomatis" is on),
            // stopping hidden monitor views first so profile folders are free.
            {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    monitor::Monitor::auto_connect_vps(&handle).await;
                });
            }
            tunnel::spawn_supervisor(app.handle().clone());
            usage::spawn_scheduler(app.handle().clone());
            // Remove profile folders of accounts that are gone (deleted or
            // still-unconfirmed leftovers) before anything opens them.
            let keep: Vec<String> = app
                .state::<Accounts>()
                .0
                .lock()
                .expect("account store poisoned")
                .list()
                .into_iter()
                .map(|a| a.partition.clone())
                .collect();
            sweep_orphan_profiles(&data_dir, &keep);

            Ok(())
        })
        .on_window_event(|window, event| {
            // Main window close hides to the tray instead (Electron win.on('close')).
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && !tray::QUITTING.load(std::sync::atomic::Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = window.hide();
                    tray::refresh(&window.app_handle());
                }
            }
            // A closed account window must also stop its relay once it was the
            // account's last one.
            if let tauri::WindowEvent::Destroyed = event {
                if let Some(windows) = window.try_state::<AccountWindows>() {
                    windows.forget(&window.app_handle(), window.label());
                }
                if window.label() == "main" {
                    // The app itself is shutting down (not a hide-to-tray close):
                    // stop the tunnel/ssh child synchronously so nothing orphans.
                    if tray::QUITTING.load(std::sync::atomic::Ordering::SeqCst) {
                        tunnel::shutdown_sync(&window.app_handle());
                    }
                    if let Some(monitor) = window.try_state::<monitor::Monitor>() {
                        monitor.destroy_all(&window.app_handle());
                    }
                }
            }
            // Mirror Electron `win.on('resize')`: always relayout (normal mode
            // places the active tab; split mode computes panel geometry), and
            // refresh headers on resize while split.
            if let tauri::WindowEvent::Resized(_) = event {
                if let Some(tabs) = window.try_state::<tabs::Tabs>() {
                    tabs::place(&window.app_handle());
                    if tabs.is_split() {
                        tabs::emit(&window.app_handle());
                    }
                }
                if window.label() == "main" {
                    tray::refresh(&window.app_handle());
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to start Musecore");
}
