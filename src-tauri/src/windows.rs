//! One Muse window per account, each with its own WebView2 profile folder.
//!
//! This is the Rust counterpart of `windows.ts`. The Electron `partition:
//! persist:muse-<id>` becomes a user-data directory per account:
//!
//!     <app data>/sessions/muse-<id>/
//!
//! Two windows of the same account share that folder (same logins), windows of
//! different accounts never do.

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
}

/// Live account windows and the relay each one uses.
pub struct AccountWindows {
    sessions_dir: PathBuf,
    /// account id -> window labels currently open.
    labels: Mutex<HashMap<String, Vec<String>>>,
    /// window label -> relay shutdown switch (keeps the relay alive while open).
    relays: Mutex<HashMap<String, watch::Sender<bool>>>,
    /// incrementing counter so a reopened window gets a fresh label.
    next: Mutex<u64>,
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

    /// Waits until WebView2 has released the profile folder, so a new window can
    /// use it again. Closing a window is not instant: its processes keep the
    /// folder locked for a moment (the same trap Electron has on proxy change).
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
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
        false
    }

    /// Opens a window for the account, starting its own relay when a proxy is
    /// set. Returns the window label.
    pub async fn open(
        &self,
        app: &AppHandle,
        spec: WindowSpec,
    ) -> Result<String, String> {
        let label = {
            let mut next = self.next.lock().expect("window counter poisoned");
            *next += 1;
            format!("muse-{}-{}", spec.account_id, *next)
        };

        let proxy_arg = if let Some(upstream) = spec.upstream {
            let (tx, rx) = watch::channel(false);
            let port = relay::start(upstream, rx)
                .await
                .map_err(|e| format!("relay tidak bisa dibuat: {e}"))?;
            self.relays
                .lock()
                .expect("relay map poisoned")
                .insert(label.clone(), tx);
            // Chromium skips loopback by default: must be undone explicitly.
            Some(format!(
                "--proxy-server=socks5://127.0.0.1:{port} --proxy-bypass-list=<-loopback>"
            ))
        } else {
            None
        };

        let url: url::Url = spec
            .url
            .parse()
            .or_else(|_| "https://muse.ai".parse())
            .map_err(|e: url::ParseError| e.to_string())?;

        let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(url))
            .title(format!("Muse — {}", spec.label))
            .inner_size(1100.0, 760.0)
            .data_directory(self.profile_dir(&spec.partition));

        if let Some(arg) = &proxy_arg {
            builder = builder.additional_browser_args(arg);
        }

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

    /// Stops tracking a window that was closed (by the user or by us) and shuts
    /// its relay down. Dropping the sender alone would not stop the relay: it
    /// must be told explicitly.
    pub fn forget(&self, label: &str) {
        if let Some(sender) = self.relays.lock().expect("relay map poisoned").remove(label) {
            let _ = sender.send(true);
        }
        let mut labels = self.labels.lock().expect("label map poisoned");
        for list in labels.values_mut() {
            list.retain(|l| l != label);
        }
        labels.retain(|_, list| !list.is_empty());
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

/// Resolves the profile folder of a partition name.
pub fn profile_path(app: &AppHandle, partition: &str) -> PathBuf {
    app.state::<AccountWindows>().profile_dir(partition)
}

/// Deletes an account's profile folder. Caller must ensure its windows are
/// closed first, otherwise WebView2 keeps files locked.
pub fn wipe_profile(sessions_dir: &Path, partition: &str) -> std::io::Result<()> {
    let dir = sessions_dir.join(partition);
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    Ok(())
}
