//! One Muse window per account, each with its own WebView2 profile folder.
//!
//! This is the Rust counterpart of `windows.ts`. The Electron `partition:
//! persist:muse-<id>` becomes a user-data directory per account:
//!
//!     <app data>/sessions/muse-<id>/
//!
//! Two windows of the same account share that folder (same logins), windows of
//! different accounts never do.
//!
//! Proxy route: every account that holds a proxy gets **one** local relay for
//! all of its windows. The relay is built with the first window and stops when
//! the last window of that account closes, so a closed account never keeps a
//! port or a proxy connection alive.

use crate::proxy::Upstream;
use crate::relay;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::webview::WebviewWindowBuilder;
use tauri::{AppHandle, Manager, WebviewUrl};
use tokio::sync::watch;

/// Everything needed to build an account window from a command.
pub struct WindowSpec {
    pub account_id: String,
    pub label: String,
    pub url: String,
    /// Folder name, e.g. `muse-<id>`; resolved inside `sessions/`.
    pub partition: String,
    /// Proxy for this account; `None` connects directly.
    pub upstream: Option<Upstream>,
    /// WebView2 user data folder. Defaults to the account profile; a throwaway
    /// folder can be passed when the account was deleted while its windows close.
    pub data_dir: Option<PathBuf>,
}

/// Live account windows and the relay each account uses.
pub struct AccountWindows {
    sessions_dir: PathBuf,
    /// account id -> window labels currently open.
    labels: Mutex<HashMap<String, Vec<String>>>,
    /// account id -> running relay (shutdown switch + local port).
    relays: Mutex<HashMap<String, Relay>>,
    /// incrementing counter so a reopened window gets a fresh label.
    next: Mutex<u64>,
}

/// A local relay serving one account.
struct Relay {
    port: u16,
    /// Sending `true` stops the relay; dropping it stops it too (relay.rs).
    shutdown: watch::Sender<bool>,
}

impl AccountWindows {
    pub fn new(sessions_dir: PathBuf) -> Self {
        Self {
            sessions_dir,
            labels: Mutex::new(HashMap::new()),
            relays: Mutex::new(HashMap::new()),
            next: Mutex::new(0),
        }
    }

    /// Profile folder of one account (created on demand by WebView2).
    pub fn profile_dir(&self, partition: &str) -> PathBuf {
        self.sessions_dir.join(partition)
    }

    /// Root folder holding every account profile (`<app data>/sessions`).
    pub fn sessions_dir(&self) -> &Path {
        &self.sessions_dir
    }

    /// Waits until WebView2 has released the profile folder, so a new window can
    /// use it again. Closing a window is not instant: its processes keep the
    /// folder locked for a moment (the same trap Electron has on proxy change).
    /// Waits until WebView2 may open the profile folder: no lockfile is held
    /// and the browser environment was started once (EBWebView exists). Without
    /// the second check the first start of a fresh profile races the environment
    /// creation and fails with `0x8007139F`.
    pub async fn wait_profile_released(&self, partition: &str, timeout_ms: u64) -> bool {
        let dir = self.profile_dir(partition);
        let lock_file = dir.join("EBWebView").join("lockfile");
        let start = std::time::Instant::now();
        while start.elapsed().as_millis() < timeout_ms as u128 {
            // The lockfile is the handle WebView2 keeps open while running.
            let locked = match std::fs::OpenOptions::new().write(true).open(&lock_file) {
                Ok(_) => false,
                Err(e) => e.kind() == std::io::ErrorKind::PermissionDenied
                    || e.raw_os_error() == Some(32), // ERROR_SHARING_VIOLATION
            };
            if !locked {
                // A brand-new profile needs its environment started once.
                if dir.join("EBWebView").is_dir() {
                    return true;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
        false
    }

    /// Browser arguments for one account view (per-account route): the local
    /// SOCKS port of the VPS profile bound to this account while that
    /// profile's tunnel is online (its own pool relay is not started),
    /// otherwise the account's pool relay - reused per account - or a direct
    /// connection.
    pub async fn view_args(
        &self,
        app: &tauri::AppHandle,
        account_id: &str,
        upstream: Option<Upstream>,
    ) -> Result<Option<String>, String> {
        match crate::route::account_route(app, account_id) {
            crate::route::Route::Vps(port) => {
                // One relay per account served the pool proxy; it is unused
                // while its VPS route wins, so free its port.
                self.stop_relay(account_id);
                Ok(Some(crate::route::vps_proxy_arg(port)))
            }
            crate::route::Route::Pool | crate::route::Route::Direct => {
                self.proxy_args(account_id, upstream).await
            }
        }
    }

    /// The browser arguments that route this account through its relay, if any.
    pub async fn proxy_args(
        &self,
        account_id: &str,
        upstream: Option<Upstream>,
    ) -> Result<Option<String>, String> {
        // Reuse the account's running relay: its proxy has not changed since
        // the first window was opened (a change stops the relay first). The
        // guard is dropped here: it must never be held across the `await`
        // below (a UI-thread caller would wait on it forever).
        let running = self.relays.lock().expect("relay map poisoned").get(account_id).map(|r| r.port);
        if let Some(port) = running {
            return Ok(Some(proxy_arg(port)));
        }
        let Some(upstream) = upstream else {
            return Ok(None);
        };
        let (shutdown, rx) = watch::channel(false);
        let port = relay::start_labeled(upstream, rx, account_id)
            .await
            .map_err(|e| format!("relay tidak bisa dibuat: {e}"))?;
        // Two views of one account can start a relay at the same time: the
        // loser is stopped, everybody uses the first one.
        let mut relays = self.relays.lock().expect("relay map poisoned");
        if let Some(relay) = relays.get(account_id) {
            let _ = shutdown.send(true);
            return Ok(Some(proxy_arg(relay.port)));
        }
        relays.insert(account_id.to_string(), Relay { port, shutdown });
        Ok(Some(proxy_arg(port)))
    }

    /// Opens a window for the account, using the account's relay when a proxy is
    /// set. Returns the window label.
    pub async fn open(&self, app: &AppHandle, spec: WindowSpec) -> Result<String, String> {
        let label = {
            let mut next = self.next.lock().expect("window counter poisoned");
            *next += 1;
            format!("muse-{}-{}", spec.account_id, *next)
        };

        let proxy_arg = self.view_args(app, &spec.account_id, spec.upstream).await?;

        let url: url::Url = spec
            .url
            .parse()
            .or_else(|_| "https://muse.ai".parse())
            .map_err(|e: url::ParseError| e.to_string())?;

        let data_dir = spec
            .data_dir
            .clone()
            .unwrap_or_else(|| self.profile_dir(&spec.partition));

        let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(url))
            .title(format!("Muse — {}", spec.label))
            .inner_size(1100.0, 760.0)
            .data_directory(data_dir);

        if let Some(arg) = &proxy_arg {
            builder = builder.additional_browser_args(arg);
        }

        // Autofill the account's email on Muse's login page (when one is stored).
        if let Some(script) = app
            .try_state::<crate::Accounts>()
            .and_then(|accounts| {
                let store = accounts.0.lock().ok()?;
                store
                    .get(&spec.account_id)
                    .and_then(|a| crate::accounts::email_autofill_script(&a.email))
            })
        {
            builder = builder.initialization_script(script);
        }

        builder = builder
            .on_new_window({
                let app = app.clone();
                move |url, _| match crate::tabs::classify_link(&url) {
                    crate::tabs::LinkTarget::InView => tauri::webview::NewWindowResponse::Allow,
                    crate::tabs::LinkTarget::External => {
                        crate::tabs::open_link_outside(&app, &url);
                        tauri::webview::NewWindowResponse::Deny
                    }
                    crate::tabs::LinkTarget::Block => tauri::webview::NewWindowResponse::Deny,
                }
            })
            .on_navigation({
                let app = app.clone();
                move |url| match crate::tabs::classify_link(url) {
                    crate::tabs::LinkTarget::InView => true,
                    crate::tabs::LinkTarget::External => {
                        crate::tabs::open_link_outside(&app, url);
                        false
                    }
                    crate::tabs::LinkTarget::Block => false,
                }
            });

        builder = builder.on_download(crate::tabs::download_handler(
            app.clone(),
            spec.account_id.clone(),
        ));

        let account_for_tz = spec.account_id.clone();
        builder = builder.on_page_load(move |window, _payload| {
            let app = window.app_handle();
            let tz = crate::timezone::effective_for(app, &account_for_tz);
            let locale = crate::timezone::locale_effective_for(app, &account_for_tz);
            crate::timezone::apply_to_view(window.as_ref(), tz.as_deref(), locale.as_deref());
        });

        builder
            .build()
            .map_err(|e| format!("window gagal dibuka: {e}"))?;

        self.labels
            .lock()
            .expect("label map poisoned")
            .entry(spec.account_id)
            .or_default()
            .push(label.clone());

        Ok(label)
    }

    /// Stops tracking a window that was closed (by the user or by us). The
    /// account's relay is shut down once its last window is gone: dropping the
    /// sender alone would not stop it, it must be told explicitly.
    pub fn forget(&self, app: &AppHandle, label: &str) {
        let mut labels = self.labels.lock().expect("label map poisoned");
        let Some(account_id) = labels
            .iter_mut()
            .find_map(|(id, list)| {
                list.retain(|l| l != label);
                list.is_empty().then(|| id.clone())
            })
        else {
            return;
        };
        labels.remove(&account_id);
        drop(labels);

        // The relay is shared with the account's tab views and hidden monitor:
        // only stop it when no other viewer is still alive.
        self.stop_relay_if_idle(app, &account_id);
    }

    /// Stops the account's relay no matter how many windows are tracked. Used
    /// before its route changes, so the next window starts a fresh relay.
    pub fn stop_relay(&self, account_id: &str) {
        if let Some(relay) = self.relays.lock().expect("relay map poisoned").remove(account_id) {
            let _ = relay.shutdown.send(true);
        }
    }

    /// Drops a relay nobody uses any more (its last viewer closed).
    ///
    /// The relay is one per account, shared by every embedded view of that
    /// account (tabs, standalone windows, hidden monitor). A caller that just
    /// closed one view must not kill the relay while another view still points
    /// at its port; it is only stopped once no viewer is left.
    pub fn stop_relay_if_idle(&self, app: &AppHandle, account_id: &str) {
        let has_window = self
            .labels
            .lock()
            .expect("label map poisoned")
            .get(account_id)
            .is_some_and(|list| !list.is_empty());
        let has_tab = app
            .try_state::<crate::tabs::Tabs>()
            .is_some_and(|tabs| tabs.tab_for(account_id).is_some());
        let has_monitor = app
            .try_state::<crate::monitor::Monitor>()
            .is_some_and(|monitor| monitor.active_ids().iter().any(|id| id == account_id));
        if has_window || has_tab || has_monitor {
            return;
        }
        self.stop_relay(account_id);
    }

    /// Account that owns an open standalone window label.
    pub fn owner_of(&self, label: &str) -> Option<String> {
        let labels = self.labels.lock().expect("label map poisoned");
        labels
            .iter()
            .find_map(|(id, list)| list.iter().any(|l| l == label).then(|| id.clone()))
    }

    /// Labels of every open window of an account.
    pub fn open_labels(&self, account_id: &str) -> Vec<String> {
        self.labels
            .lock()
            .expect("label map poisoned")
            .get(account_id)
            .cloned()
            .unwrap_or_default()
    }
}

/// Chromium skips loopback by default: the bypass list must be undone.
fn proxy_arg(port: u16) -> String {
    format!("--proxy-server=socks5://127.0.0.1:{port} --proxy-bypass-list=<-loopback>")
}

/// Gap between panels of the split grid (logical px), shared by both sides.
pub const GUTTER: f64 = 6.0;

/// Column count for `count` panels inside `width` pixels (logical).
///
/// Mirrored by `ui/layout.ts` (`columnsFor`): the embedded Muse views are placed
/// by the Rust side while the panel headers are drawn by the React side, so both
/// must agree on the grid. Panels narrower than `min_panel` are never produced:
/// the row count grows instead.
pub fn columns_for(count: usize, width: f64, min_panel: f64) -> usize {
    if count <= 1 {
        return 1;
    }
    let fit = ((width + GUTTER) / (min_panel + GUTTER)).floor().max(1.0) as usize;
    fit.clamp(1, count)
}

/// Deletes an account's profile folder. Caller must ensure its windows are
/// closed first, otherwise WebView2 keeps files locked.
///
/// `partition` is a folder name inside `sessions/`; anything that could
/// escape that folder (`..`, separators, a drive prefix) is refused so a
/// hand-edited `accounts.json` cannot make this delete another directory.
pub fn wipe_profile(sessions_dir: &Path, partition: &str) -> std::io::Result<()> {
    let name = partition.trim();
    let safe = !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains(':')
        && !name.contains("..")
        && !name.chars().any(|c| c.is_control());
    if !safe {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "nama profil tidak valid",
        ));
    }
    let dir = sessions_dir.join(name);
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipe_profile_refuses_escaping_partition_names() {
        let root = std::env::temp_dir().join("museroom-wipe-profile-test");
        let sessions = root.join("sessions");
        let victim = root.join("victim");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&sessions).unwrap();
        std::fs::create_dir_all(&victim).unwrap();
        std::fs::write(victim.join("keep.txt"), b"keep").unwrap();

        for bad in ["", ".", "..", "../victim", "..\\victim", "C:\\victim", "a/b"] {
            assert!(wipe_profile(&sessions, bad).is_err(), "must refuse {bad:?}");
        }
        assert!(victim.join("keep.txt").exists());

        std::fs::create_dir_all(sessions.join("muse-1")).unwrap();
        wipe_profile(&sessions, "muse-1").unwrap();
        assert!(!sessions.join("muse-1").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn proxy_arg_routes_loopback_through_the_relay() {
        let arg = proxy_arg(54321);
        assert!(arg.contains("--proxy-server=socks5://127.0.0.1:54321"));
        // Without this WebView2 lets 127.0.0.1 go direct, which would bypass the
        // relay (and so the upstream proxy) for the whole app.
        assert!(arg.contains("--proxy-bypass-list=<-loopback>"));
    }

    #[test]
    fn columns_follow_the_available_width() {
        // One panel is always one column, however narrow.
        assert_eq!(columns_for(0, 900.0, 480.0), 1);
        assert_eq!(columns_for(1, 100.0, 480.0), 1);
        // Wide enough for three 480px panels (6px gutter between them).
        assert_eq!(columns_for(4, 2000.0, 480.0), 4.min(4));
        assert_eq!(columns_for(4, 1600.0, 480.0), 3);
        // Narrow: one column, so extra panels wrap into rows.
        assert_eq!(columns_for(3, 700.0, 480.0), 1);
    }
}
