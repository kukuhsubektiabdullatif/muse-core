//! Route selection shared by every Muse view.
//!
//! VPS profiles are assigned per account (like the proxy pool), with a lock
//! exactly like pool entries: an unlocked VPS may be shared by any number of
//! accounts, a locked one is exclusive to the account that locked it.
//!
//! While the tunnel of the profile bound to an account is online, that
//! account's views use that profile's local SOCKS5 port
//! (`--proxy-server=socks5://127.0.0.1:<port>`); when it is not online the
//! account falls back to its own proxy-pool relay (or a direct connection).
//!
//! "Wajib lewat VPS" is per account as well: an account bound to a VPS profile
//! cannot open Muse while that profile's tunnel is offline. Accounts without a
//! VPS binding keep using their pool proxy / direct connection.

use crate::tunnel::{Tunnel, TunnelStatus};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tauri::Manager;

/// Host of the local tunnel port handed to WebView2.
pub const VPS_PROXY_HOST: &str = "127.0.0.1";

/// Effective route of an account view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// The account's VPS SOCKS5 tunnel on its local port.
    Vps(u16),
    /// The account's own proxy-pool relay.
    Pool,
    /// No proxy.
    Direct,
}

/// The account's VPS port (while its tunnel is online) wins over its pool
/// proxy; otherwise the pool proxy is used when the account has one, else a
/// direct connection.
pub fn choose_route(vps_port: Option<u16>, has_pool_proxy: bool) -> Route {
    match vps_port {
        Some(port) => Route::Vps(port),
        None if has_pool_proxy => Route::Pool,
        None => Route::Direct,
    }
}

/// Chromium arguments routing a view through the local VPS SOCKS5 port.
/// Loopback is normally skipped by Chromium, so the bypass list is undone.
pub fn vps_proxy_arg(port: u16) -> String {
    format!("--proxy-server=socks5://{VPS_PROXY_HOST}:{port} --proxy-bypass-list=<-loopback>")
}

/// Parses the local SOCKS port form field: empty or `0` means automatic.
#[allow(dead_code)]
pub fn parse_local_port(text: &str) -> Result<u16, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(0);
    }
    if !text.chars().all(|c| c.is_ascii_digit()) {
        return Err("port lokal harus angka 0-65535".into());
    }
    text.parse::<u16>().map_err(|_| "port lokal harus 0-65535".into())
}

/// Live status of one VPS profile (off when its runner never started).
pub fn profile_status(app: &tauri::AppHandle, profile_id: &str) -> TunnelStatus {
    app.try_state::<Tunnel>()
        .map(|t| t.0.status_of(profile_id))
        .unwrap_or_else(|| TunnelStatus::off(profile_id))
}

/// The account's assigned VPS port while that profile's tunnel is online.
fn account_vps_port(app: &tauri::AppHandle, account_id: &str) -> (Option<String>, Option<u16>) {
    let vps_id = {
        let Some(accounts) = app.try_state::<crate::Accounts>() else {
            return (None, None);
        };
        let store = accounts.0.lock().expect("account store poisoned");
        store.get(account_id).and_then(|a| a.vps_id.clone())
    };
    let port = vps_id.as_deref().and_then(|id| {
        app.try_state::<Tunnel>()
            .and_then(|t| t.0.get(id))
            .and_then(|r| r.status().socks_port())
    });
    (vps_id, port)
}

/// Effective route of an account right now.
pub fn account_route(app: &tauri::AppHandle, account_id: &str) -> Route {
    let (vps_id, vps_port) = account_vps_port(app, account_id);
    let has_pool = {
        let Some(accounts) = app.try_state::<crate::Accounts>() else {
            return Route::Direct;
        };
        let store = accounts.0.lock().expect("account store poisoned");
        store.get(account_id).and_then(|a| a.proxy_id.clone()).is_some()
    };
    let _ = vps_id;
    choose_route(vps_port, has_pool)
}

/// Whether this account is blocked by "Wajib lewat VPS": it is bound to a VPS
/// profile and `required` is on while that profile's tunnel is offline.
fn vps_block(app: &tauri::AppHandle, account_id: &str) -> Option<(String, String)> {
    let vps_id = {
        let accounts = app.try_state::<crate::Accounts>()?;
        let store = accounts.0.lock().expect("account store poisoned");
        store.get(account_id).and_then(|a| a.vps_id.clone())
    }?;
    if profile_status(app, &vps_id).socks_port().is_some() {
        return None;
    }
    let state = app.try_state::<crate::Vps>()?;
    let store = state.0.lock().expect("vps store poisoned");
    if !store.required() {
        return None;
    }
    let name = store.get(&vps_id).map(|p| p.name.clone())?;
    Some((vps_id, name))
}

/// Whether Muse may be opened for this account right now. `required` + its
/// bound VPS profile offline blocks with a message naming the profile.
pub fn gate_for(app: &tauri::AppHandle, account_id: &str) -> Result<(), String> {
    match vps_block(app, account_id) {
        Some((_, name)) => Err(format!(
            "Mode wajib VPS aktif. Profil VPS: {}.",
            if name.is_empty() { "-" } else { name.as_str() }
        )),
        None => Ok(()),
    }
}

/// Whether `account_id` is currently blocked by "Wajib lewat VPS".
pub fn is_blocked(app: &tauri::AppHandle, account_id: &str) -> bool {
    vps_block(app, account_id).is_some()
}

/// Which online state each profile's open views were built for.
fn last_online() -> &'static Mutex<HashMap<String, bool>> {
    static LAST: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    LAST.get_or_init(|| Mutex::new(HashMap::new()))
}

fn route_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// Guards the route reconfiguration (only one reopen at a time).
pub async fn lock_route() -> tokio::sync::MutexGuard<'static, ()> {
    route_lock().lock().await
}

/// Called by a profile runner after every status change. When that profile's
/// tunnel flips between offline and online, only the accounts bound to that
/// profile are reopened on the new route (others keep their views).
///
/// The reopen itself runs as a serialized task (a second flip waits for the
/// first to finish) and is skipped before `setup` registered the tab state.
pub fn sync_route(app: &tauri::AppHandle, status: &TunnelStatus) {
    let Some(profile_id) = status.profile_id.clone() else {
        return;
    };
    let online = status.is_online();
    let changed = {
        let mut map = last_online().lock().expect("route map poisoned");
        let prev = map.insert(profile_id.clone(), online).unwrap_or(false);
        prev != online
    };
    if !changed {
        return;
    }
    if app.try_state::<crate::tabs::Tabs>().is_none() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _guard = lock_route().await;
        let account_ids: Vec<String> = app
            .try_state::<crate::Accounts>()
            .map(|accounts| {
                let store = accounts.0.lock().expect("account store poisoned");
                store
                    .list()
                    .into_iter()
                    .filter(|a| a.vps_id.as_deref() == Some(profile_id.as_str()))
                    .map(|a| a.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        crate::reopen_accounts_for_route(&app, &account_ids).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tunnel::State;

    fn status(state: State, port: Option<u16>) -> TunnelStatus {
        TunnelStatus {
            state,
            profile_id: Some("p1".into()),
            host: Some("203.0.113.10".into()),
            port,
            error: None,
        }
    }

    #[test]
    fn online_vps_wins_over_pool_proxy() {
        let online = status(State::Online, Some(23456));
        let port = online.socks_port();
        assert_eq!(choose_route(port, true), Route::Vps(23456));
        assert_eq!(choose_route(port, false), Route::Vps(23456));
    }

    #[test]
    fn offline_falls_back_to_pool_or_direct() {
        for state in [State::Off, State::Connecting, State::Error] {
            let off = status(state, None);
            let port = off.socks_port();
            assert_eq!(choose_route(port, true), Route::Pool);
            assert_eq!(choose_route(port, false), Route::Direct);
            // A stale port must not leak while the tunnel is not online.
            let stale = status(state, Some(1080));
            let port = stale.socks_port();
            assert_eq!(choose_route(port, true), Route::Pool);
            assert_eq!(choose_route(port, false), Route::Direct);
        }
    }

    #[test]
    fn account_without_vps_binding_is_never_on_vps() {
        // choose_route(None, ..) is pool/direct: an unassigned account never
        // borrows another account's tunnel port.
        assert_eq!(choose_route(None, true), Route::Pool);
        assert_eq!(choose_route(None, false), Route::Direct);
    }

    #[test]
    fn vps_arg_routes_loopback_through_the_tunnel() {
        let arg = vps_proxy_arg(23456);
        assert_eq!(
            arg,
            "--proxy-server=socks5://127.0.0.1:23456 --proxy-bypass-list=<-loopback>"
        );
    }

    #[test]
    fn local_port_parsing() {
        assert_eq!(parse_local_port(""), Ok(0));
        assert_eq!(parse_local_port("  0 "), Ok(0));
        assert_eq!(parse_local_port("10808"), Ok(10808));
        assert_eq!(parse_local_port("65535"), Ok(65535));
        assert!(parse_local_port("65536").is_err());
        assert!(parse_local_port("-1").is_err());
        assert!(parse_local_port("abc").is_err());
    }
}
