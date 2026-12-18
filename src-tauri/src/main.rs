//! Musecore — Tauri + Rust.
//!
//! Features are ported one at a time from the Electron version (`muse-core-bak`).
//! Done so far:
//!   1. account persistence (`accounts.json`)
//!   2. one Muse window per account, with its own WebView2 profile folder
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
mod windows;

use accounts::{Account, AccountInput, AccountPatch, AccountStore};
use proxies::{ProxyInput, ProxyStore, ProxyView};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};
use windows::{AccountWindows, WindowSpec};

/// Account list + mutations, shared across IPC calls.
struct Accounts(Mutex<AccountStore>);

/// Proxy pool, shared across IPC calls.
struct Proxies(Mutex<ProxyStore>);

fn lock<'a>(accounts: &'a State<'_, Accounts>) -> std::sync::MutexGuard<'a, AccountStore> {
    accounts.0.lock().expect("account store poisoned")
}

#[tauri::command]
fn accounts_list(accounts: State<'_, Accounts>) -> Vec<Account> {
    lock(&accounts).list().into_iter().cloned().collect()
}

#[tauri::command]
fn accounts_add(accounts: State<'_, Accounts>, input: Option<AccountInput>) -> Result<Account, String> {
    lock(&accounts)
        .create(input.unwrap_or_default())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn accounts_update(accounts: State<'_, Accounts>, id: String, patch: AccountPatch) -> Result<Option<Account>, String> {
    lock(&accounts).update(&id, patch).map_err(|e| e.to_string())
}

#[tauri::command]
fn accounts_remove(accounts: State<'_, Accounts>, id: String) -> Result<Option<Account>, String> {
    lock(&accounts).remove(&id).map_err(|e| e.to_string())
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
        let store = lock(&accounts);
        store.get(&id).cloned()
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
        let store = proxies.0.lock().expect("proxy store poisoned");
        store.upstream(proxy_id)
    });

    let spec = WindowSpec {
        account_id: account.id.clone(),
        label: account.label.clone(),
        url: account.last_url.clone(),
        partition: account.partition.clone(),
        upstream,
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
    let windows = app.state::<AccountWindows>();
    let labels = windows.open_labels(&id);
    let mut closed = 0;
    for label in labels {
        if let Some(window) = app.get_webview_window(&label) {
            window.close().map_err(|e| e.to_string())?;
            closed += 1;
        }
        windows.forget(&label);
    }
    Ok(closed)
}

// ---------------------------------------------------------------------------
// Proxy pool
// ---------------------------------------------------------------------------

#[tauri::command]
fn proxies_list(proxies: State<'_, Proxies>) -> Vec<ProxyView> {
    proxies.0.lock().expect("proxy store poisoned").list_view()
}

/// Adds a proxy. `None` means host:port was already in the pool.
#[tauri::command]
fn proxies_add(proxies: State<'_, Proxies>, input: ProxyInput) -> Result<Option<ProxyView>, String> {
    if input.port == 0 {
        return Err("port harus 1-65535".into());
    }
    let mut store = proxies.0.lock().expect("proxy store poisoned");
    store
        .add(input)
        .map(|added| added.map(|e| store.list_view().into_iter().find(|v| v.id == e.id).unwrap()))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn proxies_remove(app: AppHandle, id: String) -> Result<bool, String> {
    let removed = {
        let proxies = app.state::<Proxies>();
        let mut store = proxies.0.lock().expect("proxy store poisoned");
        store.remove(&id).map_err(|e| e.to_string())?.is_some()
    };
    if removed {
        // Nobody may keep pointing at a proxy that no longer exists.
        let accounts = app.state::<Accounts>();
        let mut account_store = lock(&accounts);
        let affected: Vec<String> = account_store
            .all()
            .iter()
            .filter(|a| a.proxy_id.as_deref() == Some(id.as_str()))
            .map(|a| a.id.clone())
            .collect();
        for account_id in affected {
            account_store
                .update(&account_id, AccountPatch { proxy_id: Some(None), ..Default::default() })
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(removed)
}

/// Connects an account through a proxy (or `None` for a direct connection).
///
/// Changing the route reopens the account's windows so the new network path is
/// used; the profile folder stays the same, so logins are untouched.
#[tauri::command]
async fn accounts_set_proxy(app: AppHandle, id: String, proxy_id: Option<String>) -> Result<String, String> {
    {
        let accounts = app.state::<Accounts>();
        let mut store = lock(&accounts);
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
            pool.assign(proxy, &id).map_err(|e| e.to_string())?;
        }
    }

    // Reopen the account's windows on the new route.
    let had_windows = !accounts_open_windows(app.clone(), id.clone()).is_empty();
    accounts_close(app.clone(), id.clone()).await?;
    if had_windows {
        // WebView2 keeps the profile locked for a moment after its window
        // closes; reopening too early fails with 0x8007139F.
        let partition = {
            let accounts = app.state::<Accounts>();
            let store = lock(&accounts);
            store.get(&id).map(|a| a.partition.clone())
        };
        if let Some(partition) = partition {
            let windows = app.state::<AccountWindows>();
            if !windows.wait_profile_released(&partition, 5000).await {
                return Err("profil akun masih terkunci, coba lagi sebentar".into());
            }
        }
        return accounts_open(app, id).await;
    }
    Ok(String::new())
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
            proxies_list,
            proxies_add,
            proxies_remove,
            accounts_set_proxy,
        ])
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            println!("[musecore] data dir: {}", data_dir.display());
            app.manage(Accounts(Mutex::new(AccountStore::load(&data_dir))));
            app.manage(Proxies(Mutex::new(ProxyStore::load(&data_dir))));

            let sessions = data_dir.join("sessions");
            std::fs::create_dir_all(&sessions)?;
            app.manage(AccountWindows::new(sessions));

            // Main window: the app's own UI.
            tauri::webview::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
                .title("Musecore")
                .inner_size(1100.0, 760.0)
                .build()?;

            // Optional experiment: a second window through the local proxy relay.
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
            // A closed account window must also stop its relay.
            if let tauri::WindowEvent::Destroyed = event {
                if let Some(windows) = window.try_state::<AccountWindows>() {
                    windows.forget(window.label());
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to start Musecore");
}
