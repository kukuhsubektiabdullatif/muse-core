//! Musecore — Tauri + Rust.
//!
//! Features are ported one at a time from the Electron version (`muse-core-bak`).
//! Done so far: account persistence, plus the proxy relay experiment.
//!
//! Experiment mode (optional, needs the environment variables):
//!   MUSE_PROXY_KIND=socks5|http, MUSE_PROXY_HOST, MUSE_PROXY_PORT,
//!   MUSE_PROXY_USER, MUSE_PROXY_PASS, MUSE_CHECK_URL
//! When those are set, a window opens through the local relay to prove proxy
//! routing still works.

mod accounts;
mod proxy;
mod relay;

use accounts::{Account, AccountInput, AccountPatch, AccountStore};
use std::sync::Mutex;
use tauri::{Manager, State};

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

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            accounts_list,
            accounts_add,
            accounts_update,
            accounts_remove,
        ])
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            println!("[musecore] data dir: {}", data_dir.display());
            app.manage(Accounts(Mutex::new(AccountStore::load(&data_dir))));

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
        .run(tauri::generate_context!())
        .expect("failed to start Musecore");
}
