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
#[cfg(windows)]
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
  // Approval cards: visible Izinkan/Selalu izinkan/Tolak buttons, detail
  // from the card around them (same detection as Android).
  const labels = /^(izinkan|selalu izinkan|allow|always allow|setuju|approve|tolak|deny|reject)$/i;
  const approvals = [];
  document.querySelectorAll('button,[role="button"]').forEach((b) => {
    const text = (b.innerText || b.textContent || '').trim();
    const r = b.getBoundingClientRect();
    if (!labels.test(text) || r.width === 0 || r.height === 0) return;
    let el = b;
    for (let i = 0; i < 8 && el.parentElement; i++) {
      el = el.parentElement;
      const txt = (el.innerText || '').trim();
      if (txt.length > 40 && txt.length < 4000) break;
    }
    const detail = (el.innerText || '').trim().replace(/\n{3,}/g, '\n\n');
    if (!detail) return;
    const id = 'mr' + Math.abs(detail.split('').reduce((a, c) => ((a << 5) - a + c.charCodeAt(0)) | 0, 0));
    el.setAttribute('data-museroom-approval', id);
    if (!approvals.some((c) => c.id === id)) approvals.push({ id, detail: detail.slice(0, 3000) });
  });
  // Working status pill near the top centre (same signal as Android).
  const statusRe = /(sedang bekerja|sedang menanggapi|sedang memeriksa|memeriksa|sedang berpikir|sedang membuat|menggenerate|thinking|working|generating|responding|checking)/i;
  let working = false;
  document.querySelectorAll('div,span,p').forEach((el) => {
    if (working || el.children.length > 2) return;
    const text = (el.innerText || '').trim();
    if (!text || text.length > 60 || !statusRe.test(text)) return;
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.width > window.innerWidth * 0.75) return;
    if (r.top < 0 || r.top > window.innerHeight * 0.28) return;
    if (Math.abs(r.left + r.width / 2 - window.innerWidth / 2) > window.innerWidth * 0.28) return;
    working = true;
  });
  return { q, seen, approvals, working };
})()"#;

/// One new reply pulled from a view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub id: String,
    pub text: String,
}

/// One approval card pulled from a view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    pub id: String,
    pub detail: String,
}

/// Result of one drain: new replies + ids seen during priming + approval
/// cards currently visible + whether the working pill is showing.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Drained {
    pub replies: Vec<Reply>,
    pub seen: Vec<String>,
    pub approvals: Vec<Approval>,
    pub working: bool,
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
    let approvals = unwrapped
        .get("approvals")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("id")?.as_str()?.to_string();
                    let detail = item.get("detail")?.as_str()?.to_string();
                    if id.is_empty() || detail.is_empty() {
                        return None;
                    }
                    Some(Approval { id, detail })
                })
                .collect()
        })
        .unwrap_or_default();
    let working = unwrapped
        .get("working")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    Drained { replies, seen, approvals, working }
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
    let label = label.to_string();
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
                for reply in &drained.replies {
                    remember_last_reply(&account_id, &reply.text);
                    handle_message(&app, &account_id, &reply.text);
                }
                handle_approvals(&app, &label, &account_id, &drained.approvals);
                track_done(&app, &account_id, drained.working, !drained.approvals.is_empty());
            }
        }
    })
    .await;
}


// ---------------------------------------------------------------------------
// Approval cards + done notifications (Android parity)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct LiveState {
    seen_approvals: std::collections::HashSet<String>,
    working_streak: u32,
    idle_streak: u32,
    was_working: bool,
    last_done_at: Option<std::time::Instant>,
    last_reply: String,
}

fn live_states() -> &'static Mutex<std::collections::HashMap<String, LiveState>> {
    static STATES: std::sync::OnceLock<Mutex<std::collections::HashMap<String, LiveState>>> =
        std::sync::OnceLock::new();
    STATES.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn remember_last_reply(account_id: &str, text: &str) {
    live_states()
        .lock()
        .expect("live states poisoned")
        .entry(account_id.to_string())
        .or_default()
        .last_reply = text.to_string();
}

fn account_label(app: &AppHandle, account_id: &str) -> String {
    app.try_state::<Accounts>()
        .and_then(|accounts| {
            let store = accounts.0.lock().ok()?;
            store.get(account_id).map(|a| a.label.clone())
        })
        .unwrap_or_else(|| "Muse".into())
}

fn notifications_on(app: &AppHandle) -> bool {
    app.try_state::<Settings>()
        .is_some_and(|s| s.0.lock().expect("settings poisoned").get().notifications_enabled)
}

fn approval_kind(detail: &str) -> String {
    let title = detail.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let kind: String = title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .collect();
    let kind = kind.trim().chars().take(60).collect::<String>();
    if kind.is_empty() { "persetujuan".into() } else { kind }
}

fn always_allowed(app: &AppHandle, account_id: &str, kind: &str) -> bool {
    let key = format!("{account_id}|{kind}");
    app.try_state::<Settings>().is_some_and(|s| {
        s.0.lock()
            .expect("settings poisoned")
            .get()
            .approval_always
            .contains(&key)
    })
}

fn record_decision(app: &AppHandle, account_id: &str, label: &str, decision: &str, kind: &str, detail: &str) {
    let Some(settings) = app.try_state::<Settings>() else { return };
    let mut store = settings.0.lock().expect("settings poisoned");
    let current = store.get();
    let mut always = current.approval_always.clone();
    if decision == "always" {
        let key = format!("{account_id}|{kind}");
        if !always.contains(&key) {
            always.push(key);
        }
    }
    let decision_label = match decision {
        "allow" => "Diizinkan",
        "always" => "Selalu diizinkan (jenis yang sama)",
        "auto" => "Diizinkan otomatis (selalu izinkan)",
        _ => "Ditolak",
    };
    let entry = format!(
        "{} · {} · {} · jenis {} · {}",
        crate::proxies::now_iso(),
        label,
        decision_label,
        kind,
        detail.replace('\n', " ").chars().take(240).collect::<String>()
    );
    let mut log = vec![entry];
    log.extend(current.approval_log.iter().cloned());
    log.truncate(100);
    let _ = store.update(crate::settings::SettingsPatch {
        approval_always: Some(always),
        approval_log: Some(log),
        ..Default::default()
    });
}

/// Presses the approval button in the account's page. If the card changed
/// or vanished, the account is opened instead of pressing blindly.
fn apply_decision(app: &AppHandle, label: &str, account_id: &str, approval_id: &str, decision: &str) {
    let wanted: &[&str] = match decision {
        "always" => &["selalu izinkan", "always allow", "izinkan", "allow"],
        "allow" | "auto" => &["izinkan", "allow", "setuju", "approve"],
        _ => &["tolak", "deny", "reject"],
    };
    let wanted_json = serde_json::to_string(wanted).unwrap_or_else(|_| "[]".into());
    let script = format!(
        r#"(() => {{
          const wanted = {wanted_json};
          const card = document.querySelector('[data-museroom-approval="{approval_id}"]');
          if (!card) return 'tidak-ada';
          const btns = Array.from(card.querySelectorAll('button,[role="button"]'));
          for (const w of wanted) {{
            for (const b of btns) {{
              const t = (b.innerText || b.textContent || '').trim().toLowerCase();
              if (t === w) {{ b.click(); return 'ok:' + t; }}
            }}
          }}
          return 'tidak-ada';
        }})()"#
    );
    let Some(view) = app.get_webview(label) else {
        let app = app.clone();
        let id = account_id.to_string();
        tauri::async_runtime::spawn(async move {
            let _ = crate::accounts_show(app, id).await;
        });
        return;
    };
    let app = app.clone();
    let account_id = account_id.to_string();
    std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let ok = view
            .eval_with_callback(script, move |result| {
                let _ = tx.send(result);
            })
            .is_ok()
            && rx
                .recv_timeout(Duration::from_millis(2000))
                .map(|raw| raw.contains("ok:"))
                .unwrap_or(false);
        if !ok {
            tauri::async_runtime::spawn(async move {
                let _ = crate::accounts_show(app, account_id).await;
            });
        }
    });
}

/// New approval card -> toast with detail + Izinkan/Selalu izinkan/Tolak
/// actions (no need to open the chat first). Kinds already set to
/// "Selalu izinkan" are pressed automatically and logged.
fn handle_approvals(app: &AppHandle, label: &str, account_id: &str, approvals: &[Approval]) {
    if approvals.is_empty() {
        live_states()
            .lock()
            .expect("live states poisoned")
            .entry(account_id.to_string())
            .or_default()
            .seen_approvals
            .clear();
        return;
    }
    for approval in approvals {
        let fresh = live_states()
            .lock()
            .expect("live states poisoned")
            .entry(account_id.to_string())
            .or_default()
            .seen_approvals
            .insert(approval.id.clone());
        if !fresh {
            continue;
        }
        let kind = approval_kind(&approval.detail);
        let name = account_label(app, account_id);
        if always_allowed(app, account_id, &kind) {
            record_decision(app, account_id, &name, "auto", &kind, &approval.detail);
            apply_decision(app, label, account_id, &approval.id, "allow");
            continue;
        }
        if !notifications_on(app) {
            continue;
        }
        let summary = approval
            .detail
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("Butuh persetujuan")
            .chars()
            .take(120)
            .collect::<String>();
        let app_action = app.clone();
        let label = label.to_string();
        let account_id = account_id.to_string();
        let approval_id = approval.id.clone();
        let detail = approval.detail.clone();
        show_toast_actions(
            format!("{name} butuh persetujuan"),
            summary,
            detail.clone(),
            vec![
                ("Izinkan".to_string(), "allow".to_string()),
                ("Selalu izinkan".to_string(), "always".to_string()),
                ("Tolak".to_string(), "deny".to_string()),
            ],
            move |decision| {
                if decision.is_empty() {
                    // Body click: open the account chat.
                    let app = app_action.clone();
                    let id = account_id.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::accounts_show(app, id).await;
                    });
                    return;
                }
                record_decision(&app_action, &account_id, &name, &decision, &kind, &detail);
                apply_decision(&app_action, &label, &account_id, &approval_id, &decision);
            },
        );
    }
}

/// Done notification: only a real working -> idle transition, each side
/// observed at least twice in a row, never while viewing the account or
/// while an approval is waiting, at most once a minute per account.
fn track_done(app: &AppHandle, account_id: &str, working: bool, approval_waiting: bool) {
    let detail = {
        let mut states = live_states().lock().expect("live states poisoned");
        let state = states.entry(account_id.to_string()).or_default();
        if approval_waiting {
            state.idle_streak = 0;
            return;
        }
        if working {
            state.working_streak += 1;
            state.idle_streak = 0;
            if state.working_streak >= 2 {
                state.was_working = true;
            }
            return;
        }
        state.working_streak = 0;
        if !state.was_working {
            state.idle_streak = 0;
            return;
        }
        state.idle_streak += 1;
        if state.idle_streak < 2 {
            return;
        }
        state.was_working = false;
        state.idle_streak = 0;
        if state
            .last_done_at
            .is_some_and(|at| at.elapsed() < Duration::from_secs(60))
        {
            return;
        }
        state.last_done_at = Some(std::time::Instant::now());
        state.last_reply.clone()
    };
    if is_viewing_this(app, account_id) || !notifications_on(app) {
        return;
    }
    let name = account_label(app, account_id);
    let summary = detail
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.chars().take(120).collect::<String>())
        .unwrap_or_else(|| format!("Pekerjaan {name} selesai."));
    let app_click = app.clone();
    let id = account_id.to_string();
    show_toast_actions(
        format!("{name} selesai"),
        summary,
        if detail.is_empty() {
            format!("Pekerjaan {name} selesai. Klik untuk membuka chatnya.")
        } else {
            detail
        },
        Vec::new(),
        move |_| {
            let app = app_click.clone();
            let id = id.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::accounts_show(app, id).await;
            });
        },
    );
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
            // Refresh account/monitor views + tab badges (neon dot) + tray.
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
    let title = format!("{label} {}", new_reply(language));
    let account_id = account_id.to_string();
    let app_click = app.clone();
    let summary = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.chars().take(120).collect::<String>())
        .unwrap_or_default();
    show_toast_actions(title, summary, text.to_string(), Vec::new(), move |_| {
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
        crate::settings::Language::Id => "membalas",
        crate::settings::Language::En => "replied",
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

/// Detail clip: collapsed toast shows the summary line, the expanded
/// toast / notification centre shows this detail (hide-and-seek).
fn clip_body(body: &str) -> String {
    if body.chars().count() > 1200 {
        let mut clipped: String = body.chars().take(1197).collect();
        clipped.push('.');
        clipped
    } else {
        body.to_string()
    }
}

/// Toast XML with the same AppUserModelID the installed shortcut carries
/// (`id.museroom.app`), so Windows attributes the toast to MuseRoom.
fn toast_xml(title: &str, body: &str) -> String {
    toast_xml_actions(title, body, body, &[])
}

/// Summary line collapsed, detail expanded, optional action buttons
/// (Izinkan/Selalu izinkan/Tolak for approval cards).
fn toast_xml_actions(
    title: &str,
    summary: &str,
    detail: &str,
    actions: &[(String, String)],
) -> String {
    let detail_text = if detail.trim().is_empty() || detail.trim() == summary.trim() {
        String::new()
    } else {
        format!("<text>{}</text>", xml_escape(&clip_body(detail)))
    };
    let actions_xml = if actions.is_empty() {
        String::new()
    } else {
        let buttons: String = actions
            .iter()
            .map(|(label, arg)| {
                format!(
                    r#"<action content="{}" arguments="{}" activationType="foreground"/>"#,
                    xml_escape(label),
                    xml_escape(arg)
                )
            })
            .collect();
        format!("<actions>{buttons}</actions>")
    };
    let duration = if actions.is_empty() { "" } else { r#" duration="long""# };
    format!(
        r#"<toast{duration} activationType="foreground"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text>{detail_text}</binding></visual>{actions_xml}</toast>"#,
        xml_escape(title),
        xml_escape(&clip_body(summary))
    )
}

/// Shows a Windows toast; clicking it runs `on_click` (Electron
/// `showMuseNotification`). No-op on non-Windows or if the WinRT call fails.
pub fn show_toast(title: String, body: String, on_click: impl Fn() + Send + Sync + 'static) {
    show_toast_actions(title, body.clone(), body, Vec::new(), move |_| on_click());
}

/// Toast with summary + expandable detail + optional action buttons.
/// `on_action` receives the button argument, or "" for a body click.
pub fn show_toast_actions(
    title: String,
    summary: String,
    detail: String,
    actions: Vec<(String, String)>,
    on_action: impl Fn(String) + Send + Sync + 'static,
) {
    #[cfg(windows)]
    {
        let click: std::sync::Arc<dyn Fn(String) + Send + Sync> =
            std::sync::Arc::new(on_action);
        let _ = std::thread::Builder::new()
            .name("museroom-toast".into())
            .spawn(move || show_windows_toast(title, summary, detail, actions, click));
    }
    #[cfg(not(windows))]
    {
        let _ = (title, summary, detail, actions, on_action);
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
    summary: String,
    detail: String,
    actions: Vec<(String, String)>,
    on_click: std::sync::Arc<dyn Fn(String) + Send + Sync>,
) {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::Win32::System::WinRT::RoInitialize;
    use windows::Win32::System::WinRT::RO_INIT_MULTITHREADED;

    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let xml = toast_xml_actions(&title, &summary, &detail, &actions);
        let document = match XmlDocument::new() {
            Ok(doc) => doc,
            Err(e) => {
                eprintln!("[museroom] toast: xml document: {e}");
                return;
            }
        };
        if let Err(e) = document.LoadXml(&HSTRING::from(xml)) {
            eprintln!("[museroom] toast: load xml: {e}");
            return;
        }
        let notification = match ToastNotification::CreateToastNotification(&document) {
            Ok(n) => n,
            Err(e) => {
                eprintln!("[museroom] toast: create: {e}");
                return;
            }
        };
        let sequence = TOAST_SEQ.fetch_add(1, Ordering::SeqCst);
        let _ = notification.SetTag(&HSTRING::from(format!("museroom-{sequence}")));
        let _ = notification.SetGroup(&HSTRING::from("museroom"));
        let handler = TypedEventHandler::<ToastNotification, windows::core::IInspectable>::new(
            move |_sender, args| {
                // Button clicks carry their argument; body click is "".
                let mut argument = String::new();
                if let Some(args) = args.as_ref() {
                    use windows::core::Interface;
                    if let Ok(activated) =
                        args.cast::<windows::UI::Notifications::ToastActivatedEventArgs>()
                    {
                        if let Ok(value) = activated.Arguments() {
                            argument = value.to_string();
                        }
                    }
                }
                on_click(argument);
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
            "id.museroom.app",
        ))
        .or_else(|_| ToastNotificationManager::CreateToastNotifier());
        match notifier {
            Ok(notifier) => {
                if let Err(e) = notifier.Show(&notification) {
                    eprintln!("[museroom] toast: show: {e}");
                }
            }
            Err(e) => eprintln!("[museroom] toast: notifier: {e}"),
        }
        let _ = (handler,);
    }
    let _ = (title, summary, detail, actions);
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
        let long: String = "x".repeat(1300);
        let xml_actions = toast_xml_actions(
            "Purbaya butuh persetujuan",
            "ringkasan",
            "detail total",
            &[
                ("Izinkan".to_string(), "allow".to_string()),
                ("Tolak".to_string(), "deny".to_string()),
            ],
        );
        assert!(xml_actions.contains(r#"content="Izinkan" arguments="allow""#));
        assert!(xml_actions.contains("detail total"));
        let clipped = clip_body(&long);
        assert_eq!(clipped.chars().count(), 1198);
        assert!(clipped.ends_with('.'));
    }
}
