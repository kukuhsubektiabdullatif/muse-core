//! Unread replies + Windows toast — Rust counterpart of Electron's
//! `notifications.ts`.
//!
//! The remote muse.ai page cannot be preloaded, so a small watcher script is
//! injected into the view with `eval`:
//!
//!   - Each assistant turn is `[data-message-role="assistant"]` with a stable
//!     `data-message-id`. Its text starts with an "Assistant message:"
//!     screen-reader prefix which is stripped.
//!   - Replies stream in: a turn exists (sometimes empty) before its text is
//!     final. A turn is reported only once its text has been stable for ~1.5 s,
//!     yielding one toast per reply with its full text.
//!   - Everything already rendered when the watcher is installed is marked
//!     "seen", so switching accounts or reloading never produces a burst for
//!     old messages.
//!   - The Rust side drains `window.__museNotifyQueue` on a light interval and
//!     forwards each new reply to `handle_message`.

use crate::accounts::AccountPatch;
use crate::Settings;
use crate::Accounts;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// The in-page watcher (verbatim from Electron `notifications.ts`).
const WATCH_SCRIPT: &str = r#"(() => {
  if (window.__museNotifyInstalled) return true;
  window.__museNotifyInstalled = true;
  window.__museNotifyQueue = window.__museNotifyQueue || [];

  const SEL = '[data-message-role="assistant"]';
  const NOISE = /^\s*(?:Assistant message|User message|System message)\s*:\s*/i;
  const STABLE_MS = 1500;
  // The page renders a conversation asynchronously (home loads the latest
  // chat, reloads and SPA chats swap the list). Everything already in the DOM
  // when that render settles is history, not a new reply: wait until the turn
  // list has been unchanged for QUIET_MS before watching.
  const QUIET_MS = 3000;

  // Reply ids already pushed to the queue (guards against duplicate toasts).
  window.__museNotifyDone = window.__museNotifyDone || new Set();
  // Ids seen during priming, drained to Rust so a reload starts with them.
  window.__museNotifySeen = window.__museNotifySeen || [];

  const nodes = () => Array.from(document.querySelectorAll(SEL));
  const textOf = (n) => (n.innerText || '').replace(NOISE, '').trim();
  // Stable identity: the turn's message id, which Muse always provides.
  const keyOf = (n, text) => n.getAttribute('data-message-id') || 'text:' + text;

  // id -> last known text + timestamp of the last change.
  const state = new Map();
  const emitted = window.__museNotifyDone;

  let priming = true;
  let signature = null;
  let quietSince = Date.now();
  let lastHref = location.href;

  const listSignature = () => {
    const parts = [];
    for (const n of nodes()) parts.push(keyOf(n, textOf(n)));
    return parts.join('\n');
  };
  const beginPrime = (now) => {
    priming = true;
    signature = null;
    quietSince = now;
    state.clear();
  };

  const scan = () => {
    const now = Date.now();
    // SPA: opening another conversation swaps the turn list; its old messages
    // are history too.
    if (location.href !== lastHref) {
      lastHref = location.href;
      beginPrime(now);
      return;
    }
    if (priming) {
      const sig = listSignature();
      if (sig !== signature) {
        signature = sig;
        quietSince = now;
        return;
      }
      if (now - quietSince < QUIET_MS) return;
      // The list settled: mark all current turns as seen, then watch.
      nodes().forEach((n) => {
        const k = keyOf(n, textOf(n));
        if (!emitted.has(k)) {
          emitted.add(k);
          window.__museNotifySeen.push(k);
        }
      });
      state.clear();
      priming = false;
      return;
    }
    const live = new Set();
    const fresh = [];
    for (const n of nodes()) {
      const text = textOf(n);
      if (text.length < 2) continue; // still-empty shell, wait for text
      const key = keyOf(n, text);
      if (emitted.has(key)) continue;
      live.add(key);
      const prev = state.get(key);
      if (!prev || prev.text !== text) {
        state.set(key, { text, at: now });
        continue;
      }
      // Text settled and not yet reported -> report it once.
      if (now - prev.at >= STABLE_MS) {
        emitted.add(key);
        fresh.push({ id: key, text });
      }
    }
    if (fresh.length) {
      const q = window.__museNotifyQueue;
      fresh.forEach((m) => q.push(m));
    }
    // Drop tracking for turns that scrolled out of the DOM.
    for (const key of Array.from(state.keys())) if (!live.has(key)) state.delete(key);
  };

  const obs = new MutationObserver(() => {
    clearTimeout(window.__museNotifyTimer);
    window.__museNotifyTimer = setTimeout(scan, 400);
  });
  const start = () => {
    if (!document.body) return setTimeout(start, 500);
    obs.observe(document.body, { childList: true, subtree: true, characterData: true });
  };
  start();
  // A periodic pass catches serverside-stable replies even without mutations.
  setInterval(scan, 1500);
  window.__museNotifyScan = scan;
  return true;
})()"#;

const DRAIN_SCRIPT: &str = r#"(() => {
  const q = window.__museNotifyQueue || [];
  window.__museNotifyQueue = [];
  const seen = window.__museNotifySeen || [];
  window.__museNotifySeen = [];
  return { q, seen };
})()"#;

/// One new reply pulled from a view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub id: String,
    pub text: String,
}

/// Result of one drain: new replies to report + ids seen during priming.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Drained {
    pub replies: Vec<Reply>,
    pub seen: Vec<String>,
}

/// Parses the answer of `DRAIN_SCRIPT` from `eval_with_callback`: the browser
/// returns the script's JSON value directly (`{ q: [...], seen: [...] }`), while
/// a DevTools-protocol `Runtime.evaluate` answer wraps it as
/// `{ "result": { "value": ... } }`. Both shapes are accepted.
pub fn parse_drain(raw: &str) -> Drained {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Drained::default();
    };
    let unwrapped = value
        .get("result")
        .and_then(|r| r.get("value"))
        .unwrap_or(&value);
    let replies = unwrapped
        .get("q")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let text = item.get("text")?.as_str()?.to_string();
                    if text.is_empty() {
                        return None;
                    }
                    let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    Some(Reply { id, text })
                })
                .collect()
        })
        .unwrap_or_default();
    let seen = unwrapped
        .get("seen")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Drained { replies, seen }
}

/// Ids already seen per account, so a reload of the page (or the hidden
/// monitor view) starts with old messages marked as seen and never toasts
/// about chat history. Bounded so it does not grow forever.
fn seen_ids() -> &'static Mutex<std::collections::HashMap<String, Vec<String>>> {
    static SEEN: std::sync::OnceLock<Mutex<std::collections::HashMap<String, Vec<String>>>> =
        std::sync::OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

const SEEN_LIMIT: usize = 2000;

fn remember_seen(account_id: &str, ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    let mut map = seen_ids().lock().expect("seen ids poisoned");
    let list = map.entry(account_id.to_string()).or_default();
    for id in ids {
        if !list.iter().any(|x| x == id) {
            list.push(id.clone());
        }
    }
    if list.len() > SEEN_LIMIT {
        let excess = list.len() - SEEN_LIMIT;
        list.drain(0..excess);
    }
}

/// Builds the script that installs the watcher with the remembered ids seeded
/// (`window.__museNotifyDone`), so old messages are skipped from the start.
fn install_script(account_id: &str) -> String {
    let ids: Vec<String> = seen_ids()
        .lock()
        .expect("seen ids poisoned")
        .get(account_id)
        .cloned()
        .unwrap_or_default();
    let seeded = serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into());
    format!(
        "(() => {{ if (window.__museNotifyInstalled) return true; const seed = {seeded}; const done = window.__museNotifyDone || new Set(); seed.forEach((id) => done.add(id)); window.__museNotifyDone = done; }})();\n{WATCH_SCRIPT}"
    )
}

/// Labels with a watcher loop running (one loop per view; re-arming is a
/// no-op so a re-created view under the same label gets a fresh loop).
fn watched() -> &'static Mutex<std::collections::HashSet<String>> {
    static WATCHED: std::sync::OnceLock<Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    WATCHED.get_or_init(|| Mutex::new(std::collections::HashSet::new()))
}

/// Forgets the watcher of a closed view (its loop ends on its own).
pub fn forget_view(label: &str) {
    watched().lock().expect("watched poisoned").remove(label);
}

/// Installs the watcher script on a view and drains its queue every 3 s while
/// the view exists (Electron `watchMuseMessages`). New replies go through
/// `handle_message` with the account behind the view.
pub fn watch_muse_messages(app: &AppHandle, label: &str, account_id: &str) {
    let fresh = watched()
        .lock()
        .expect("watched poisoned")
        .insert(label.to_string());
    if !fresh {
        return;
    }
    let app_install = app.clone();
    let label_install = label.to_string();
    let account_id = account_id.to_string();
    tauri::async_runtime::spawn(async move {
        // Let the first page load settle before installing.
        tokio::time::sleep(Duration::from_millis(1500)).await;
        loop {
            // A view created asynchronously (monitor tab) may not exist yet.
            let mut waited = 0;
            while app_install.get_webview(&label_install).is_none() && waited < 10 {
                tokio::time::sleep(Duration::from_millis(500)).await;
                waited += 1;
            }
            if app_install.get_webview(&label_install).is_none() {
                break;
            }
            install_watcher(&app_install, &label_install, &account_id).await;
            tokio::time::sleep(Duration::from_millis(3000)).await;
            drain_once(&app_install, &label_install, &account_id).await;
        }
        watched().lock().expect("watched poisoned").remove(&label_install);
    });
}

async fn install_watcher(app: &AppHandle, label: &str, account_id: &str) {
    let Some(view) = app.get_webview(label) else {
        return;
    };
    let url = view.url().map(|u| u.to_string()).unwrap_or_default();
    if !crate::tabs::is_muse_host(&url) {
        return;
    }
    let script = install_script(account_id);
    let _ = tokio::task::spawn_blocking(move || {
        let _ = view.eval(script);
    })
    .await;
}

async fn drain_once(app: &AppHandle, label: &str, account_id: &str) {
    let Some(view) = app.get_webview(label) else {
        return;
    };
    let url = view.url().map(|u| u.to_string()).unwrap_or_default();
    if !crate::tabs::is_muse_host(&url) {
        return;
    }
    let app = app.clone();
    let account_id = account_id.to_string();
    let script = DRAIN_SCRIPT.to_string();
    let _ = tokio::task::spawn_blocking(move || {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        // `eval_with_callback` runs the script and returns its JSON result.
        if view
            .eval_with_callback(script, move |result| {
                let _ = tx.send(result);
            })
            .is_ok()
        {
            if let Ok(raw) = rx.recv_timeout(Duration::from_millis(1500)) {
                let drained = parse_drain(&raw);
                remember_seen(&account_id, &drained.seen);
                for reply in drained.replies {
                    handle_message(&app, &account_id, &reply.text);
                }
            }
        }
    })
    .await;
}

/// The reply handler (Electron `handleMessage`): count unread when the reply
/// will not be seen immediately, then show a toast unless the user is reading
/// this account or notifications are disabled.
pub fn handle_message(app: &AppHandle, account_id: &str, text: &str) {
    let account = {
        let Some(accounts) = app.try_state::<Accounts>() else {
            return;
        };
        let store = accounts.0.lock().expect("account store poisoned");
        let found = store.get(account_id).cloned();
        found
    };
    let viewing_this = is_viewing_this(app, account_id);

    if account.is_some() {
        // Every new reply is account activity for the session monitor,
        // whether or not the user is looking at it right now.
        let updated = {
            let accounts = app.state::<Accounts>();
            let mut store = accounts.0.lock().expect("account store poisoned");
            let mut patch = AccountPatch { ..Default::default() };
            if !viewing_this {
                patch.unread = Some(account.as_ref().map(|a| a.unread + 1).unwrap_or(1));
            }
            let now = crate::proxies::now_iso();
            patch.last_activity_at = Some(now);
            store.update(account_id, patch)
        };
        if let Ok(Some(updated)) = updated {
            let _ = app.emit("accounts:changed", updated);
            // Refresh slot/monitor views + tab badges (neon dot) + tray.
            crate::notify_list_changed(app);
        }
    }

    if viewing_this {
        return;
    }
    let notifications_enabled = app
        .try_state::<Settings>()
        .is_some_and(|s| s.0.lock().expect("settings poisoned").get().notifications_enabled);
    if !notifications_enabled {
        return;
    }
    let language = app
        .try_state::<Settings>()
        .map(|s| s.0.lock().expect("settings poisoned").get().language)
        .unwrap_or(crate::settings::Language::En);
    let label = account.as_ref().map(|a| a.label.clone()).unwrap_or_else(|| "Muse".into());
    let title = format!("{label} - {}", new_reply(language));
    let account_id = account_id.to_string();
    let app_click = app.clone();
    show_toast(title, text.to_string(), move || {
        let app = app_click.clone();
        let id = account_id.clone();
        tauri::async_runtime::spawn(async move {
            let _ = crate::accounts_show(app, id).await;
        });
    });
}

/// Is the user actively reading this account right now? (main window visible,
/// focused, not minimized, and this account is the focused tab/panel entry)
fn is_viewing_this(app: &AppHandle, account_id: &str) -> bool {
    let Some(window) = app.get_window("main") else {
        return false;
    };
    let visible = window.is_visible().unwrap_or(false);
    let focused = window.is_focused().unwrap_or(false);
    let minimized = window.is_minimized().unwrap_or(true);
    let active = app
        .try_state::<crate::tabs::Tabs>()
        .and_then(|tabs| tabs.active_account_id());
    visible && focused && !minimized && active.as_deref() == Some(account_id)
}

fn new_reply(language: crate::settings::Language) -> &'static str {
    match language {
        crate::settings::Language::Id => "Balasan baru",
        crate::settings::Language::En => "New reply",
    }
}

/// XML-escapes text for a toast XML document.
fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\n' | '\r' | '\t') => {}
            c => out.push(c),
        }
    }
    out
}

/// Clip like Electron: a body over 260 chars is cut to 257 plus a dot.
fn clip_body(body: &str) -> String {
    if body.chars().count() > 260 {
        let mut clipped: String = body.chars().take(257).collect();
        clipped.push('.');
        clipped
    } else {
        body.to_string()
    }
}

/// Toast XML with the same AppUserModelID the installed shortcut carries
/// (`com.noobicore.musecore`), so Windows attributes the toast to Musecore.
fn toast_xml(title: &str, body: &str) -> String {
    format!(
        r#"<toast activationType="foreground"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        xml_escape(title),
        xml_escape(&clip_body(body))
    )
}

/// Shows a Windows toast; clicking it runs `on_click` (Electron
/// `showMuseNotification`). No-op on non-Windows or if the WinRT call fails.
pub fn show_toast(title: String, body: String, on_click: impl Fn() + Send + Sync + 'static) {
    #[cfg(windows)]
    {
        let click: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(on_click);
        let _ = std::thread::Builder::new()
            .name("musecore-toast".into())
            .spawn(move || show_windows_toast(title, body, click));
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body, on_click);
    }
}

#[cfg(windows)]
static TOAST_SEQ: AtomicU64 = AtomicU64::new(1);

/// Keeps live toasts registered while their click handler is still needed.
#[cfg(windows)]
fn live_toasts() -> &'static Mutex<Vec<windows::UI::Notifications::ToastNotification>> {
    static LIVE: std::sync::OnceLock<Mutex<Vec<windows::UI::Notifications::ToastNotification>>> =
        std::sync::OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(Vec::new()))
}

#[cfg(windows)]
fn show_windows_toast(
    title: String,
    body: String,
    on_click: std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::Win32::System::WinRT::RoInitialize;
    use windows::Win32::System::WinRT::RO_INIT_MULTITHREADED;

    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let xml = toast_xml(&title, &body);
        let document = match XmlDocument::new() {
            Ok(doc) => doc,
            Err(e) => {
                eprintln!("[musecore] toast: xml document: {e}");
                return;
            }
        };
        if let Err(e) = document.LoadXml(&HSTRING::from(xml)) {
            eprintln!("[musecore] toast: load xml: {e}");
            return;
        }
        let notification = match ToastNotification::CreateToastNotification(&document) {
            Ok(n) => n,
            Err(e) => {
                eprintln!("[musecore] toast: create: {e}");
                return;
            }
        };
        let sequence = TOAST_SEQ.fetch_add(1, Ordering::SeqCst);
        let _ = notification.SetTag(&HSTRING::from(format!("musecore-{sequence}")));
        let _ = notification.SetGroup(&HSTRING::from("musecore"));
        let handler = TypedEventHandler::<ToastNotification, windows::core::IInspectable>::new(
            move |_sender, _args| {
                on_click();
                Ok(())
            },
        );
        let _ = notification.Activated(&handler);
        // Keep the notification object alive while Windows may still call back.
        live_toasts().lock().expect("toasts poisoned").push(notification.clone());
        if live_toasts().lock().expect("toasts poisoned").len() > 16 {
            live_toasts().lock().expect("toasts poisoned").remove(0);
        }
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
            "com.noobicore.musecore",
        ))
        .or_else(|_| ToastNotificationManager::CreateToastNotifier());
        match notifier {
            Ok(notifier) => {
                if let Err(e) = notifier.Show(&notification) {
                    eprintln!("[musecore] toast: show: {e}");
                }
            }
            Err(e) => eprintln!("[musecore] toast: notifier: {e}"),
        }
        let _ = (handler,);
    }
    let _ = (title, body);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drain_parses_the_queue() {
        // Raw script value (wry `eval_with_callback` on Windows returns this).
        let direct = r#"{"q":[{"id":"m1","text":"Halo"},{"id":"m2","text":""},{"bad":1},{"id":"m3","text":"Ok"}],"seen":["m0"]}"#;
        let parsed_direct = parse_drain(direct);
        let replies = parsed_direct.replies;
        assert_eq!(replies.len(), 2);
        assert_eq!(replies[0], Reply { id: "m1".into(), text: "Halo".into() });
        assert_eq!(replies[1].text, "Ok");
        assert_eq!(parsed_direct.seen, vec!["m0".to_string()]);
        let raw = r#"{"result":{"type":"object","value":{"q":[{"id":"m1","text":"Halo"},{"id":"m2","text":""},{"bad":1},{"id":"m3","text":"Ok"}],"seen":["m0",""]}}}"#;
        let parsed = parse_drain(raw);
        assert_eq!(parsed.replies.len(), 2);
        assert_eq!(parsed.seen, vec!["m0".to_string()]);
        assert!(parse_drain("not json").replies.is_empty());
        assert!(parse_drain(r#"{"result":{"type":"undefined"}}"#).replies.is_empty());
    }

    #[test]
    fn toast_xml_escapes_and_clips() {
        let xml = toast_xml("A & B <x>", "hi \"there\"");
        assert!(xml.contains("A &amp; B &lt;x&gt;"));
        assert!(xml.contains("hi &quot;there&quot;"));
        let long: String = "x".repeat(300);
        let clipped = clip_body(&long);
        assert_eq!(clipped.chars().count(), 258);
        assert!(clipped.ends_with('.'));
    }
}
