//! Muse profile discovery — Rust counterpart of Electron's `profile.ts`.
//!
//! What is here: read the login state from the account's WebView2 cookie jar
//! (`hatch_sess`) and scan the live muse.ai page for the profile name and the
//! agent avatar (a paused frame of the avatar `<video>`, drawn to a canvas as a
//! PNG data URL). A screenless page is never mutated: the script only reads.
//!
//! Discovery runs from the tab's own view: a periodic poll (every 6 s) plus a
//! few extra scans after each page load, like Electron's `startProfilePolling`
//! / `watchProfile`. Results are applied to the account record (`loggedIn`,
//! `avatar`, `profileName`, and the label unless the user renamed it) and the
//! UI is told through `accounts:changed` + `tabs:changed`.

use crate::accounts::AccountPatch;
use crate::Accounts;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Profile state read from Muse (same shape as Electron `ProfileState`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileState {
    pub logged_in: bool,
    pub avatar: Option<String>,
    pub profile_name: Option<String>,
    /// Stable identity of the avatar source (blob URL) so changes are detected.
    pub avatar_source: Option<String>,
}

/// The in-page script from Electron `profile.ts` (verbatim). Runs in muse.ai's
/// origin and returns `{ dataUrl, name, srcKey }`.
const PROFILE_SCRIPT: &str = r#"(async () => {
  // Muse renders the agent avatar as a looping <video> (blob, ~5s, multiple
  // instances). All instances share the same blob. We must capture a
  // DETERMINISTIC frame (t=0 = idle/default pose), never the live playhead,
  // otherwise the dashboard photo changes with the animation.
  const isAvatarVideo = (v) => {
    const r = v.getBoundingClientRect();
    const cls = (v.className && v.className.toString()) || '';
    if (r.width < 40 || r.width > 240) return false;
    if (Math.abs(r.width - r.height) > 8) return false;
    return /rounded|circle|inherit|avatar/i.test(cls) || Math.abs(r.width - r.height) <= 2;
  };

  const videos = Array.from(document.querySelectorAll('video')).filter(isAvatarVideo);
  // Prefer large, then a paused-at-0 instance if present.
  videos.sort((a, b) => b.getBoundingClientRect().width - a.getBoundingClientRect().width);
  const any = videos[0] || null;
  const srcKey = any ? (any.currentSrc || any.src || null) : null;

  let dataUrl = null;
  if (any) {
    const src = any.currentSrc || any.src;
    try {
      // Offscreen clone so we can seek to 0 without disturbing real playback.
      const clone = document.createElement('video');
      clone.muted = true;
      clone.playsInline = true;
      clone.preload = 'auto';
      clone.src = src;
      await new Promise((resolve, reject) => {
        const done = () => { clone.removeEventListener('loadeddata', done); resolve(null); };
        clone.addEventListener('loadeddata', done);
        clone.addEventListener('error', () => reject(new Error('load')), { once: true });
        setTimeout(done, 2500);
        clone.load();
      });
      clone.currentTime = 0;
      await new Promise((resolve) => {
        if (clone.readyState >= 2) return resolve(null);
        const done = () => { clone.removeEventListener('seeked', done); resolve(null); };
        clone.addEventListener('seeked', done);
        setTimeout(done, 1000);
      });
      const size = 128;
      const canvas = document.createElement('canvas');
      canvas.width = size;
      canvas.height = size;
      const ctx = canvas.getContext('2d');
      ctx.drawImage(clone, 0, 0, size, size);
      dataUrl = canvas.toDataURL('image/png');
      clone.removeAttribute('src');
      clone.load();
    } catch { dataUrl = null; }
  }

  // Profile name: from document title "Chat - <name>".
  let name = null;
  const titleMatch = (document.title || '').match(/^\s*(?:Chat\s*[—–-]\s*)?(.+?)\s*$/);
  if (titleMatch && titleMatch[1] && !/^muse/i.test(titleMatch[1])) {
    name = titleMatch[1].trim();
  }

  return { dataUrl, name, srcKey };
})()"#;

const MUSE_COOKIE: &str = "hatch_sess";

/// Per-tab last profile key (matches Electron's `lastKey` in the pollers).
fn profile_keys() -> &'static Mutex<HashMap<String, String>> {
    static KEYS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    KEYS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn pollers() -> &'static Mutex<HashSet<String>> {
    static POLLERS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    POLLERS.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Forgets the poller/key of a closed tab.
pub fn forget(tab_id: &str) {
    profile_keys().lock().expect("profile keys poisoned").remove(tab_id);
}

/// Starts the 6-second profile poller for a tab once (Electron
/// `startProfilePolling`). The poller ends when the tab is closed.
pub fn ensure_poller(app: &AppHandle, tab_id: &str) {
    let inserted = pollers()
        .lock()
        .expect("pollers poisoned")
        .insert(tab_id.to_string());
    if !inserted {
        return;
    }
    let app = app.clone();
    let id = tab_id.to_string();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(6000)).await;
            let exists = app
                .try_state::<crate::tabs::Tabs>()
                .is_some_and(|tabs| tabs.ids().iter().any(|x| x == &id));
            if !exists {
                break;
            }
            check_profile(&app, &id).await;
        }
        pollers().lock().expect("pollers poisoned").remove(&id);
        forget(&id);
    });
}

/// Extra scans after a page load (Electron `watchProfile`: 1.2 s, 3.5 s and
/// 7 s after `did-finish-load`). Cheap because `check_profile` drops equal
/// results.
pub fn schedule_scan(app: &AppHandle, tab_id: &str) {
    let app = app.clone();
    let id = tab_id.to_string();
    tauri::async_runtime::spawn(async move {
        for delay in [1200u64, 3500, 7000] {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            let exists = app
                .try_state::<crate::tabs::Tabs>()
                .is_some_and(|tabs| tabs.ids().iter().any(|x| x == &id));
            if !exists {
                return;
            }
            check_profile(&app, &id).await;
        }
    });
}

fn profile_key(profile: &ProfileState) -> String {
    format!(
        "{}:{}:{}",
        profile.logged_in,
        profile.profile_name.as_deref().unwrap_or(""),
        profile.avatar_source.as_deref().unwrap_or("")
    )
}

/// One poll tick: reads the profile of the tab's view (only on muse.ai) and
/// applies it to the account when its key changed.
async fn check_profile(app: &AppHandle, tab_id: &str) {
    let Some((account_id, url)) = app
        .try_state::<crate::tabs::Tabs>()
        .and_then(|tabs| tabs.tab_info(tab_id))
    else {
        return;
    };
    if !crate::tabs::is_muse_host(&url) {
        return;
    }
    let Some(view) = app.get_webview(tab_id) else {
        return;
    };
    // The tab's view may have navigated since the tab state was recorded.
    let live_url = view.url().map(|u| u.to_string()).unwrap_or_else(|_| url.clone());
    if !crate::tabs::is_muse_host(&live_url) {
        return;
    }
    let profile = read_profile(&view).await;
    // The view (or the tab) may have gone while the scan was running.
    let still_open = app
        .try_state::<crate::tabs::Tabs>()
        .is_some_and(|tabs| tabs.ids().iter().any(|x| x == tab_id));
    if !still_open {
        return;
    }
    let key = profile_key(&profile);
    let key_changed = {
        let keys = profile_keys().lock().expect("profile keys poisoned");
        keys.get(tab_id) != Some(&key)
    };
    // The scan can also differ from what the account record still says (a
    // label/name saved by an earlier version, e.g. a title prefix that was not
    // stripped). Compare against the record too, not only the last scan key.
    let stored = app
        .try_state::<Accounts>()
        .and_then(|accounts| accounts.0.lock().expect("account store poisoned").get(&account_id).cloned());
    let record_stale = stored.as_ref().is_some_and(|account| {
        let logged_in_differs = account.logged_in != profile.logged_in;
        let name_differs = profile
            .profile_name
            .as_deref()
            .is_some_and(|name| account.profile_name.as_deref() != Some(name) || (!account.name_edited && account.label != name));
        let avatar_differs = profile.avatar.is_some() && account.avatar != profile.avatar;
        logged_in_differs || name_differs || avatar_differs
    });
    if !key_changed && !record_stale {
        // Still check the usage snapshot (cheap, only when missing/stale).
        if profile.logged_in {
            refresh_usage(app, &account_id, &view).await;
        }
        return;
    }
    profile_keys()
        .lock()
        .expect("profile keys poisoned")
        .insert(tab_id.to_string(), key);
    apply_profile(app, &account_id, &profile);
    if profile.logged_in {
        refresh_usage(app, &account_id, &view).await;
    }
}

/// Applies a discovered profile to the account record (Electron
/// `handleProfile`): `loggedIn`, `avatar`, `profileName`; the label follows the
/// profile name unless the user renamed the account manually.
fn apply_profile(app: &AppHandle, account_id: &str, profile: &ProfileState) {
    let Some(accounts) = app.try_state::<Accounts>() else {
        return;
    };
    let existing = {
        let store = accounts.0.lock().expect("account store poisoned");
        store.get(account_id).cloned()
    };
    let Some(existing) = existing else {
        return;
    };
    let mut patch = AccountPatch {
        logged_in: Some(profile.logged_in),
        avatar: Some(profile.avatar.clone().or(existing.avatar.clone())),
        ..Default::default()
    };
    if let Some(name) = &profile.profile_name {
        patch.profile_name = Some(Some(name.clone()));
        if !existing.name_edited {
            patch.label = Some(name.clone());
        }
    }
    let updated = {
        let mut store = accounts.0.lock().expect("account store poisoned");
        store.update(account_id, patch).ok().flatten()
    };
    let Some(updated) = updated else {
        return;
    };
    let logged_in_changed = updated.logged_in != existing.logged_in;
    let _ = app.emit("accounts:changed", updated);
    // Keep tab labels/avatars in sync with the refreshed profile.
    crate::tabs::emit(app);
    crate::tray::refresh(app);
    // Login state changed: (re)start or stop this account's hidden tab, and
    // count it as activity for the session monitor.
    if logged_in_changed {
        {
            let accounts = app.state::<Accounts>();
            let mut store = accounts.0.lock().expect("account store poisoned");
            if let Ok(Some(active)) = store.note_activity(account_id) {
                let _ = app.emit("accounts:changed", active);
            }
        }
        if let Some(monitor) = app.try_state::<crate::monitor::Monitor>() {
            let state = monitor.inner().clone();
            let handle = app.clone();
            tauri::async_runtime::spawn(async move {
                state.start(&handle);
            });
        }
    }
}

/// Full pipeline: login cookie + avatar/name scan (Electron `readProfile`).
async fn read_profile(view: &tauri::Webview) -> ProfileState {
    let logged_in = read_login_state(view).await;
    if !logged_in {
        return ProfileState::default();
    }
    let scan = scan_profile(view).await;
    ProfileState {
        logged_in: true,
        avatar: scan.0,
        profile_name: scan.1,
        avatar_source: scan.2,
    }
}

/// Where a one-shot callback result is sent (the callback runs on the main
/// thread; the async caller awaits the channel).
fn settle<T>(slot: &std::sync::Arc<std::sync::Mutex<Option<tokio::sync::oneshot::Sender<T>>>>, value: T) {
    if let Some(tx) = slot.lock().expect("profile slot poisoned").take() {
        let _ = tx.send(value);
    }
}

fn channel<T>() -> (
    std::sync::Arc<std::sync::Mutex<Option<tokio::sync::oneshot::Sender<T>>>>,
    tokio::sync::oneshot::Receiver<T>,
) {
    let (tx, rx) = tokio::sync::oneshot::channel();
    (std::sync::Arc::new(std::sync::Mutex::new(Some(tx))), rx)
}

/// Whether the view's profile holds a Muse login cookie (`hatch_sess`).
async fn read_login_state(view: &tauri::Webview) -> bool {
    #[cfg(windows)]
    {
        let (slot, rx) = channel::<bool>();
        let done = slot.clone();
        let sent = view.with_webview(move |platform| {
            use windows::core::{Interface, PCWSTR};
            use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2;
            use webview2_com::GetCookiesCompletedHandler;

            let result: Result<(), String> = (|| unsafe {
                            let core = platform.controller().CoreWebView2().map_err(|e| e.to_string())?;
                let webview2 = core.cast::<ICoreWebView2_2>().map_err(|e| e.to_string())?;
                let manager = webview2.CookieManager().map_err(|e| e.to_string())?;
                let uri = windows::core::HSTRING::from("https://muse.ai");
                let slot = slot.clone();
                let handler = GetCookiesCompletedHandler::create(Box::new(move |hr, cookies| {
                    let mut logged = false;
                    if hr.is_ok() {
                        if let Some(list) = cookies {
                            logged = cookies_have_login(&list);
                        }
                    }
                    settle(&slot, logged);
                    Ok(())
                }));
                manager
                    .GetCookies(PCWSTR::from_raw(uri.as_ptr()), &handler)
                    .map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(err) = result {
                eprintln!("[museroom] profile cookie: {err}");
                settle(&done, false);
            }
        });
        if sent.is_err() {
            return false;
        }
        // A closed/unresponsive view may never invoke the cookie callback:
        // never let the poller hang on it.
        match tokio::time::timeout(Duration::from_secs(10), rx).await {
            Ok(Ok(logged)) => logged,
            _ => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = view;
        false
    }
}

/// Checks the cookie list for a non-empty `hatch_sess` on a Muse domain.
#[cfg(windows)]
unsafe fn cookies_have_login(list: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CookieList) -> bool {
    use windows::core::PWSTR;
    use webview2_com::take_pwstr;
    let mut count = 0u32;
    if list.Count(&mut count).is_err() {
        return false;
    }
    for index in 0..count {
        let Ok(cookie) = list.GetValueAtIndex(index) else { continue };
        let mut name = PWSTR::null();
        let mut value = PWSTR::null();
        let mut domain = PWSTR::null();
        if cookie.Name(&mut name).is_err()
            || cookie.Value(&mut value).is_err()
            || cookie.Domain(&mut domain).is_err()
        {
            continue;
        }
        let (name, value, domain) = (take_pwstr(name), take_pwstr(value), take_pwstr(domain));
        if name == MUSE_COOKIE && (domain == "muse.ai" || domain == ".muse.ai") && !value.is_empty() {
            return true;
        }
    }
    false
}

/// Refresh the account's usage snapshot when stale: current profile poll tick
/// (6s) calls this; it is a no-op unless the snapshot is missing or >10 min.
pub async fn refresh_usage(app: &AppHandle, account_id: &str, view: &tauri::Webview) {
    crate::usage::refresh_if_stale(app, account_id, view).await;
}

/// Reads the avatar frame + profile name from the live page through the
/// DevTools protocol (`Runtime.evaluate` with `awaitPromise`, which handles the
/// async script). Returns `(dataUrl, name, srcKey)`.
async fn scan_profile(view: &tauri::Webview) -> (Option<String>, Option<String>, Option<String>) {
    #[cfg(windows)]
    {
        let (slot, rx) = channel::<String>();
        let done = slot.clone();
        let sent = view.with_webview(move |platform| {
            use windows::core::PCWSTR;
            use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
            let result: Result<(), String> = (|| unsafe {
                            let core = platform.controller().CoreWebView2().map_err(|e| e.to_string())?;
                let params = serde_json::json!({
                    "expression": PROFILE_SCRIPT,
                    "awaitPromise": true,
                    "returnByValue": true,
                })
                .to_string();
                let method = windows::core::HSTRING::from("Runtime.evaluate");
                let params = windows::core::HSTRING::from(params);
                let slot = slot.clone();
                let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
                    let out = if hr.is_ok() { json } else { String::new() };
                    settle(&slot, out);
                    Ok(())
                }));
                core.CallDevToolsProtocolMethod(
                    PCWSTR::from_raw(method.as_ptr()),
                    PCWSTR::from_raw(params.as_ptr()),
                    &handler,
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(err) = result {
                eprintln!("[museroom] profile scan: {err}");
                settle(&done, String::new());
            }
        });
        if sent.is_err() {
            return (None, None, None);
        }
        // The in-page script has its own 2.5 s + 1 s waits; a missing answer
        // (closed view) must not stall the 6-second poller forever.
        let raw = match tokio::time::timeout(Duration::from_secs(10), rx).await {
            Ok(Ok(raw)) => raw,
            _ => String::new(),
        };
        parse_scan(&raw)
    }
    #[cfg(not(windows))]
    {
        let _ = view;
        (None, None, None)
    }
}

/// Parses the DevTools `Runtime.evaluate` answer:
/// `{ "result": { "value": { "dataUrl": .., "name": .., "srcKey": .. } } }`.
fn parse_scan(raw: &str) -> (Option<String>, Option<String>, Option<String>) {
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return (None, None, None);
    };
    let Some(found) = value.get("result").and_then(|r| r.get("value")) else {
        return (None, None, None);
    };
    let string = |key: &str| -> Option<String> {
        found
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .filter(|s| !s.is_empty())
    };
    (string("dataUrl"), string("name"), string("srcKey"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_key_changes_with_name_and_source() {
        let a = ProfileState { logged_in: true, avatar: None, profile_name: Some("Wakwaw".into()), avatar_source: Some("blob:1".into()) };
        let b = ProfileState { logged_in: true, avatar: None, profile_name: Some("Other".into()), avatar_source: Some("blob:1".into()) };
        assert_ne!(profile_key(&a), profile_key(&b));
        let c = ProfileState::default();
        assert_eq!(profile_key(&c), "false::");
    }

    #[test]
    fn scan_answer_parses_value() {
        let raw = r#"{"result":{"type":"object","value":{"dataUrl":"data:image/png;base64,AAA","name":"Wakwaw","srcKey":"blob:https://muse.ai/x"}}}"#;
        let (avatar, name, source) = parse_scan(raw);
        assert_eq!(avatar.as_deref(), Some("data:image/png;base64,AAA"));
        assert_eq!(name.as_deref(), Some("Wakwaw"));
        assert_eq!(source.as_deref(), Some("blob:https://muse.ai/x"));
        assert_eq!(parse_scan("not json"), (None, None, None));
        assert_eq!(parse_scan(r#"{"result":{"type":"undefined"}}"#), (None, None, None));
    }
}
