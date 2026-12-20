//! Route selection shared by every Muse view.
//!
//! While the single VPS tunnel is online, every account view uses its local
//! SOCKS5 port (`--proxy-server=socks5://127.0.0.1:<port>`); otherwise each
//! account falls back to its own proxy-pool relay (or a direct connection).
//! Also owns the "Wajib lewat VPS" gate: with `required` on and the tunnel not
//! online, opening Muse is refused.

use crate::tunnel::{Tunnel, TunnelStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use tauri::Manager;

/// Host of the local tunnel port handed to WebView2.
pub const VPS_PROXY_HOST: &str = "127.0.0.1";

/// Effective route of an account view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Shared VPS SOCKS5 tunnel on the local port.
    Vps(u16),
    /// The account's own proxy-pool relay.
    Pool,
    /// No proxy.
    Direct,
}

/// VPS online wins over the per-account pool proxy; otherwise the pool proxy
/// is used when the account has one, else a direct connection.
pub fn choose_route(status: &TunnelStatus, has_pool_proxy: bool) -> Route {
    match status.socks_port() {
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

/// Current tunnel status (off when the tunnel state is not registered yet).
pub fn tunnel_status(app: &tauri::AppHandle) -> TunnelStatus {
    app.try_state::<Tunnel>()
        .map(|t| t.0.status())
        .unwrap_or_default()
}

/// Whether Muse may be opened right now. `required` + tunnel not online blocks
/// with a message naming the selected profile (shown as a banner by the UI).
pub fn gate(app: &tauri::AppHandle) -> Result<(), String> {
    let (required, selected_name) = {
        let Some(state) = app.try_state::<crate::Vps>() else {
            return Ok(());
        };
        let store = state.0.lock().expect("vps store poisoned");
        let name = store.selected_profile().map(|p| p.name.clone()).unwrap_or_default();
        (store.required(), name)
    };
    if required && !tunnel_status(app).is_online() {
        let name = if selected_name.is_empty() { "-".to_string() } else { selected_name };
        return Err(format!("Mode wajib VPS aktif. Profil terpilih: {name}."));
    }
    Ok(())
}

/// Last online state the open views were built for.
static LAST_ONLINE: AtomicBool = AtomicBool::new(false);
fn route_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// Guards the route reconfiguration (only one reopen at a time).
pub async fn lock_route() -> tokio::sync::MutexGuard<'static, ()> {
    route_lock().lock().await
}

/// Called by the tunnel runner after every status change. When the tunnel
/// flips between offline and online, every open view (tabs, standalone account
/// windows, hidden monitor views) is reopened on the new route.
///
/// The reopen itself runs as a serialized task (a second flip waits for the
/// first to finish) and is skipped before `setup` registered the tab state.
pub fn sync_route(app: &tauri::AppHandle, status: &TunnelStatus) {
    let online = status.is_online();
    if LAST_ONLINE.swap(online, Ordering::SeqCst) == online {
        return;
    }
    if app.try_state::<crate::tabs::Tabs>().is_none() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _guard = lock_route().await;
        crate::reopen_all_for_route(&app).await;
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
        assert_eq!(choose_route(&online, true), Route::Vps(23456));
        assert_eq!(choose_route(&online, false), Route::Vps(23456));
    }

    #[test]
    fn offline_falls_back_to_pool_or_direct() {
        for state in [State::Off, State::Connecting, State::Error] {
            let off = status(state, None);
            assert_eq!(choose_route(&off, true), Route::Pool);
            assert_eq!(choose_route(&off, false), Route::Direct);
            // A stale port must not leak while the tunnel is not online.
            let stale = status(state, Some(1080));
            assert_eq!(choose_route(&stale, true), Route::Pool);
            assert_eq!(choose_route(&stale, false), Route::Direct);
        }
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
