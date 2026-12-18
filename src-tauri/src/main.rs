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
mod proxy;
mod relay;
mod windows;

use accounts::{Account, AccountInput, AccountPatch, AccountStore};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};
use windows::{AccountWindows, WindowSpec};

/// Account list + mutations, shared across IPC calls.
struct Accounts(Mutex<AccountStore>);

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
/// The window uses the account's own profile folder, so logins are isolated.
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

    // Proxy: not wired to accounts yet (next step), so connect directly.
    let spec = WindowSpec {
        account_id: account.id.clone(),
        label: account.label.clone(),
        url: account.last_url.clone(),
        partition: account.partition.clone(),
        upstream: None,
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
        ])
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            println!("[musecore] data dir: {}", data_dir.display());
            app.manage(Accounts(Mutex::new(AccountStore::load(&data_dir))));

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
