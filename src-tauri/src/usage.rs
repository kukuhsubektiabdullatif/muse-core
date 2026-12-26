//! Muse usage / quota scanner (fitur status usage di kartu akun).
//!
//! Muse's Settings → General → Usage panel is fed by a Next.js server action
//! (`fetchSubscriptionAction`) that answers a JSON flight stream:
//!
//!     {"success":true,"subscription":{"subscriptionType":"FREE",
//!      "tier":{"name":"Muse Free",...},
//!      "usage":{"percentUsed":0,"resetsAt":...,"quotaStatus":"SUFFICIENT"},
//!      "statusSubtitle":"Weekly limit resets on Dec 27",
//!      "usageRowLabel":"Free plan","usageRowValueLabel":"0% used",
//!      "topupRowValueLabel":"0% used (1B tokens left)", ...}}
//!
//! The action id is a build hash that changes with each deployment, so the
//! script finds it at runtime from the loaded `_next` chunks (the chunk that
//! references `fetchSubscriptionAction`). The scan runs inside the account's
//! own WebView (cookie jar, proxy/VPS route), never in Rust's HTTP stack.

use crate::accounts::{AccountPatch, AccountUsage};
use crate::Accounts;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

fn refreshing() -> &'static AtomicBool {
    static BUSY: AtomicBool = AtomicBool::new(false);
    &BUSY
}

/// RAII guard for the global `refreshing` flag: releasing it on drop means a
/// panic or an early return in a scan can never leave the scanner stuck off.
struct RefreshGuard;

impl RefreshGuard {
    fn acquire() -> Option<Self> {
        (!refreshing().swap(true, Ordering::SeqCst)).then_some(RefreshGuard)
    }
}

impl Drop for RefreshGuard {
    fn drop(&mut self) {
        refreshing().store(false, Ordering::SeqCst);
    }
}

use crate::tabs::is_muse_host as is_muse_url;

/// Interval of the background quota refresh (accounts that have a running
/// monitor/tab view; sleeping accounts are skipped until woken).
const REFRESH_EVERY: Duration = Duration::from_secs(300);
/// Skip a tab-triggered refresh when the snapshot is still fresh.
const FRESH_FOR_SECS: i64 = 600;

/// In-page script: find the `fetchSubscriptionAction` id in the loaded Next.js
/// chunks, call it with the same RSC headers the Settings dialog uses, return
/// the raw flight response. Resolves to a JSON string `{ ok, body?, error? }`.
const SCAN_SCRIPT: &str = r#"(async () => {
  try {
    if (location.hostname !== 'muse.ai') return JSON.stringify({ ok: false, error: 'not muse' });
    let action = window.__museUsageActionV2 || null;
    if (!action) {
      const urls = Array.from(new Set(
        Array.from(document.scripts).map(s => s.src).filter(Boolean)
          .concat(performance.getEntriesByType('resource').map(r => r.name).filter(n => n.includes('/_next/')))
      ));
      for (const src of urls) {
        try {
          const text = await (await fetch(src)).text();
          const i = text.indexOf('fetchSubscriptionAction');
          if (i < 0) continue;
          // The chunk registers several server actions side by side
          // (createServerReference("<id>", ..., "<name>")); take the id right
          // before THIS name, not the first one in the slice (which can belong
          // to the previous action, e.g. startSurveyAction).
          const before = text.slice(Math.max(0, i - 200), i);
          const ids = before.match(/"[0-9a-f]{30,}"/g);
          if (ids && ids.length) { action = ids[ids.length - 1].slice(1, -1); break; }
        } catch {}
      }
      if (!action) return JSON.stringify({ ok: false, error: 'action id tidak ditemukan' });
      window.__museUsageActionV2 = action;
    }
    const tree = JSON.stringify(["", { children: ["(authenticated)", { children: ["(shell)", { children: [["path", "", "oc", null], { children: ["__PAGE__", {}, null, null, 0] }, null, null, 0] }, null, null, 0] }, null, null, 0] }, null, null, 0]);
    const res = await fetch('/', {
      method: 'POST',
      credentials: 'include',
      headers: {
        Accept: 'text/x-component',
        'next-action': action,
        'next-router-state-tree': encodeURIComponent(tree)
      },
      body: JSON.stringify([{ includeAgreement: true }])
    });
    const text = await res.text();
    if (!res.ok) {
      window.__museUsageActionV2 = null;
      return JSON.stringify({ ok: false, error: 'HTTP ' + res.status });
    }
    return JSON.stringify({ ok: true, body: text });
  } catch (e) {
    return JSON.stringify({ ok: false, error: String(e && e.message || e) });
  }
})()"#;

/// Parses the RSC flight response of `fetchSubscriptionAction` into the
/// account's usage snapshot. `updated_at` is filled by the caller.
pub fn parse_subscription(body: &str, updated_at: &str) -> Result<AccountUsage, String> {
    // Flight lines look like `0:{"a":"$@1",...}` / `1:{"success":true,...}`;
    // the subscription object may also be a plain JSON body (tests/mocks).
    let mut candidates: Vec<&str> = vec![body];
    for line in body.lines() {
        if let Some((_, rest)) = line.split_once(':') {
            if rest.starts_with('{') {
                candidates.push(rest);
            }
        }
    }
    let mut subscription: Option<Value> = None;
    for candidate in candidates {
        let Ok(value) = serde_json::from_str::<Value>(candidate) else {
            continue;
        };
        if let Some(sub) = value.get("subscription") {
            if sub.is_object() {
                subscription = Some(sub.clone());
                break;
            }
        }
    }
    let Some(sub) = subscription else {
        return Err("respons usage Muse tidak ditemukan".into());
    };
    let str_of = |v: &Value, key: &str| v.get(key).and_then(|x| x.as_str()).map(|s| s.to_string());
    let num_of = |v: &Value, key: &str| v.get(key).and_then(|x| x.as_f64());
    let usage = sub.get("usage").cloned().unwrap_or(Value::Null);
    let tier = sub.get("tier").cloned().unwrap_or(Value::Null);
    let plan = str_of(&sub, "usageRowLabel")
        .or_else(|| str_of(&tier, "name"))
        .or_else(|| str_of(&sub, "subscriptionType"))
        .unwrap_or_default();
    let percent_used = num_of(&usage, "percentUsed").unwrap_or(0.0);
    let resets_at = usage.get("resetsAt").and_then(|x| x.as_i64());
    let updated = AccountUsage {
        plan,
        percent_used,
        quota_status: str_of(&usage, "quotaStatus"),
        resets_at,
        status_subtitle: str_of(&sub, "statusSubtitle"),
        used_label: str_of(&sub, "usageRowValueLabel"),
        topup_label: str_of(&sub, "topupRowLabel"),
        topup_value_label: str_of(&sub, "topupRowValueLabel"),
        topup_balance: sub.get("topupBalance").and_then(|x| x.as_i64()),
        topup_total: sub.get("topupTotal").and_then(|x| x.as_i64()),
        updated_at: updated_at.to_string(),
    };
    Ok(updated)
}

/// Evaluates `SCAN_SCRIPT` in a WebView via CDP (`Runtime.evaluate` with
/// `awaitPromise`), same technique as `profile.rs`.
async fn scan_view(view: &tauri::Webview) -> Result<AccountUsage, String> {
    #[cfg(windows)]
    {
        use ::windows::core::PCWSTR;
        use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
        let (tx, rx) = tokio::sync::oneshot::channel::<String>();
        let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(tx)));
        let slot2 = slot.clone();
        let sent = view.with_webview(move |platform| {
            let result: Result<(), String> = (|| unsafe {
                let core = platform.controller().CoreWebView2().map_err(|e| e.to_string())?;
                let params = serde_json::json!({
                    "expression": SCAN_SCRIPT,
                    "awaitPromise": true,
                    "returnByValue": true,
                })
                .to_string();
                let method = ::windows::core::HSTRING::from("Runtime.evaluate");
                let params = ::windows::core::HSTRING::from(params);
                let slot = slot2.clone();
                let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
                    let out = if hr.is_ok() { json } else { String::new() };
                    if let Some(tx) = slot.lock().expect("usage slot poisoned").take() {
                        let _ = tx.send(out);
                    }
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
                if let Some(tx) = slot.lock().expect("usage slot poisoned").take() {
                    // Serialize so quotes/backslashes in the OS error string
                    // cannot produce a malformed JSON reply.
                    let reply = serde_json::json!({ "error": err }).to_string();
                    let _ = tx.send(reply);
                }
            }
        });
        if sent.is_err() {
            return Err("with_webview gagal".into());
        }
        // A closed view may never answer the CDP call; don't let the scan
        // (and the global `refreshing` flag) hang forever.
        let raw = match tokio::time::timeout(Duration::from_secs(15), rx).await {
            Ok(Ok(raw)) => raw,
            _ => String::new(),
        };
        decode_eval(&raw)
    }
    #[cfg(not(windows))]
    {
        let _ = view;
        Err("usage hanya didukung di Windows".into())
    }
}

/// Decodes the CDP `Runtime.evaluate` answer: the script resolves to a JSON
/// string `{ ok, body?, error? }`, which CDP returns as `result.value`.
fn decode_eval(raw: &str) -> Result<AccountUsage, String> {
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return Err("jawaban CDP tidak valid".into());
    };
    let Some(inner) = value.get("result").and_then(|r| r.get("value")).and_then(|v| v.as_str()) else {
        let desc = value
            .get("result")
            .and_then(|r| r.get("description"))
            .and_then(|v| v.as_str())
            .unwrap_or("tidak ada hasil");
        return Err(desc.to_string());
    };
    let Ok(reply) = serde_json::from_str::<Value>(inner) else {
        return Err("jawaban scan tidak valid".into());
    };
    if reply.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        let err = reply.get("error").and_then(|v| v.as_str()).unwrap_or("scan gagal");
        return Err(err.to_string());
    }
    let body = reply.get("body").and_then(|v| v.as_str()).unwrap_or("");
    parse_subscription(body, &crate::proxies::now_iso())
}

/// Finds a live WebView of an account: its open tab view, otherwise its hidden
/// background monitor view. `None` for sleeping/logged-out accounts.
fn view_for(app: &AppHandle, account_id: &str) -> Option<tauri::Webview> {
    if let Some(tabs) = app.try_state::<crate::tabs::Tabs>() {
        if let Some(tab_id) = tabs.tab_for(account_id) {
            if let Some(view) = app.get_webview(&tab_id) {
                return Some(view);
            }
        }
    }
    app.get_webview(&format!("monitor-{account_id}"))
}

fn store_usage(app: &AppHandle, account_id: &str, usage: AccountUsage) {
    let updated = {
        let Some(accounts) = app.try_state::<Accounts>() else {
            return;
        };
        let mut store = accounts.0.lock().expect("account store poisoned");
        store
            .update(account_id, AccountPatch { usage: Some(Some(usage)), ..Default::default() })
            .ok()
            .flatten()
    };
    if let Some(acc) = updated {
        let _ = app.emit("accounts:changed", acc);
    }
}

/// Scans one account through a given view and saves the snapshot.
async fn scan_and_store(app: &AppHandle, account_id: &str, view: &tauri::Webview) {
    let on_muse = view.url().map(|u| u.to_string()).unwrap_or_default();
    if !is_muse_url(&on_muse) {
        return;
    }
    let resp = scan_view(view).await;
    if let Ok(usage) = resp {
        store_usage(app, account_id, usage);
        crate::notify_list_changed(app);
    }
}

/// Refreshes every logged-in account that currently has a view (tab or hidden
/// monitor). Returns how many snapshots were updated.
pub async fn refresh_all(app: &AppHandle) -> usize {
    let Some(_guard) = RefreshGuard::acquire() else {
        return 0;
    };
    let ids: Vec<String> = app
        .try_state::<Accounts>()
        .map(|accounts| {
            let store = accounts.0.lock().expect("account store poisoned");
            store
                .list()
                .into_iter()
                .filter(|a| a.logged_in && !a.asleep)
                .map(|a| a.id.clone())
                .collect()
        })
        .unwrap_or_default();
    let mut updated = 0;
    for id in ids {
        let Some(view) = view_for(app, &id) else {
            continue;
        };
        if !is_muse_url(&view.url().map(|u| u.to_string()).unwrap_or_default()) {
            continue;
        }
        let before = app
            .try_state::<Accounts>()
            .and_then(|a| a.0.lock().expect("account store poisoned").get(&id).and_then(|acc| acc.usage.clone()));
        scan_and_store(app, &id, &view).await;
        let after = app
            .try_state::<Accounts>()
            .and_then(|a| a.0.lock().expect("account store poisoned").get(&id).and_then(|acc| acc.usage.clone()));
        if after != before && after.is_some() {
            updated += 1;
        }
    }
    if updated > 0 {
        crate::notify_list_changed(app);
    }
    updated
}

/// Called from the profile poller after a successful profile read, with the
/// account's tab view: scans the usage action only when there is no snapshot
/// yet or it is older than `FRESH_FOR_SECS`.
pub async fn refresh_if_stale(app: &AppHandle, account_id: &str, view: &tauri::Webview) {
    let needs = app
        .try_state::<Accounts>()
        .map(|accounts| {
            let store = accounts.0.lock().expect("account store poisoned");
            match store.get(account_id).and_then(|a| a.usage.as_ref()) {
                None => true,
                Some(usage) => age_secs(&usage.updated_at).unwrap_or(i64::MAX) > FRESH_FOR_SECS,
            }
        })
        .unwrap_or(false);
    if !needs {
        return;
    }
    let Some(_guard) = RefreshGuard::acquire() else {
        return;
    };
    let on_muse = view.url().map(|u| u.to_string()).unwrap_or_default();
    if is_muse_url(&on_muse) {
        scan_and_store(app, account_id, view).await;
    }
}

/// Retries the usage scan a few times after a hidden monitor view loads, so an
/// account that is only monitored (not open in a tab) gets its snapshot
/// without waiting for the 5-minute background scheduler.
pub fn schedule_monitor_scan(app: &AppHandle, account_id: &str, view: &tauri::Webview) {
    let app = app.clone();
    let account_id = account_id.to_string();
    let view = view.clone();
    tauri::async_runtime::spawn(async move {
        for delay in [2000u64, 5000, 9000] {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            if app.get_webview(&format!("monitor-{account_id}")).is_none() {
                return;
            }
            refresh_if_stale(&app, &account_id, &view).await;
        }
    });
}

/// Age of an ISO-8601 UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`) in seconds.
fn age_secs(iso: &str) -> Option<i64> {
    parse_iso_secs(iso).map(|t| now_secs() - t)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Minimal `YYYY-MM-DDTHH:MM:SSZ` -> unix seconds (same format `now_iso` emits).
fn parse_iso_secs(iso: &str) -> Option<i64> {
    let b = iso.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let n = |range: std::ops::Range<usize>| iso.get(range)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (n(11..13)?, n(14..16)?, n(17..19)?);
    Some(days_from_civil(y, m, d) * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Howard Hinnant's days-from-civil.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Background quota refresh (monitor/tab views only; no extra WebViews).
pub fn spawn_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // Give the first account views time to load after startup.
        tokio::time::sleep(Duration::from_secs(25)).await;
        loop {
            let handle = app.clone();
            let _ = tokio::task::spawn_blocking(move || {
                tauri::async_runtime::block_on(refresh_all(&handle));
            })
            .await;
            tokio::time::sleep(REFRESH_EVERY).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "0:{\"a\":\"$@1\",\"q\":\"\",\"i\":false}\n1:{\"success\":true,\"subscription\":{\"subscriptionType\":\"FREE\",\"tier\":{\"tierId\":\"hatch_free\",\"name\":\"Muse Free\",\"tierCode\":\"HATCH_FREE\",\"isPaid\":false,\"rank\":0},\"usage\":{\"state\":\"METERED\",\"percentUsed\":37,\"resetsAt\":1798352257,\"quotaStatus\":\"SUFFICIENT\"},\"statusSubtitle\":\"Weekly limit resets on Dec 27\",\"usageRowLabel\":\"Free plan\",\"usageRowValueLabel\":\"37% used\",\"usageRowFooter\":null,\"billingSubtitle\":null,\"topupBalance\":40000000,\"topupTotal\":40000000,\"topupRowLabel\":\"Additional tokens\",\"topupRowValueLabel\":\"5% used (950M tokens left)\",\"topupEligible\":true}}";

    #[test]
    fn parses_flight_stream_subscription() {
        let usage = parse_subscription(SAMPLE, "2026-12-20T12:00:00Z").unwrap();
        assert_eq!(usage.plan, "Free plan");
        assert!((usage.percent_used - 37.0).abs() < f64::EPSILON);
        assert_eq!(usage.quota_status.as_deref(), Some("SUFFICIENT"));
        assert_eq!(usage.resets_at, Some(1798352257));
        assert_eq!(usage.status_subtitle.as_deref(), Some("Weekly limit resets on Dec 27"));
        assert_eq!(usage.used_label.as_deref(), Some("37% used"));
        assert_eq!(usage.topup_label.as_deref(), Some("Additional tokens"));
        assert_eq!(usage.topup_value_label.as_deref(), Some("5% used (950M tokens left)"));
        assert_eq!(usage.topup_balance, Some(40_000_000));
        assert_eq!(usage.topup_total, Some(40_000_000));
        assert_eq!(usage.updated_at, "2026-12-20T12:00:00Z");
    }

    #[test]
    fn parses_plain_json_and_falls_back_to_tier_name() {
        let body = r#"{"success":true,"subscription":{"subscriptionType":"PRO","tier":{"name":"Muse Pro"},"usage":{"percentUsed":82.5,"quotaStatus":"SUFFICIENT"}}}"#;
        let usage = parse_subscription(body, "x").unwrap();
        assert_eq!(usage.plan, "Muse Pro");
        assert_eq!(usage.percent_used, 82.5);
        assert_eq!(usage.resets_at, None);
    }

    #[test]
    fn rejects_missing_or_broken_subscription() {
        assert!(parse_subscription("not json", "x").is_err());
        assert!(parse_subscription("0:{\"ok\":true}\n1:{\"success\":false}", "x").is_err());
        assert!(parse_subscription("0:{\"a\":\"$@1\"}\n1:{\"subscription\":null}", "x").is_err());
    }

    #[test]
    fn decodes_cdp_eval_answer_and_errors() {
        let inner = serde_json::json!({ "ok": true, "body": SAMPLE }).to_string();
        let cdp = serde_json::json!({ "result": { "type": "string", "value": inner } }).to_string();
        let usage = decode_eval(&cdp).unwrap();
        assert_eq!(usage.plan, "Free plan");

        let err_inner = serde_json::json!({ "ok": false, "error": "action id tidak ditemukan" }).to_string();
        let cdp_err = serde_json::json!({ "result": { "type": "string", "value": err_inner } }).to_string();
        assert!(decode_eval(&cdp_err).unwrap_err().contains("action id"));

        assert!(decode_eval("bukan json").is_err());
    }

    #[test]
    fn iso_parse_roundtrips_now_iso() {
        let iso = crate::proxies::now_iso();
        let parsed = parse_iso_secs(&iso).expect("format now_iso");
        assert!((now_secs() - parsed).abs() < 5);
        assert_eq!(parse_iso_secs("2000-01-01T00:00:00Z"), Some(946_684_800));
        assert!(age_secs("bukan-iso").is_none());
    }
}
