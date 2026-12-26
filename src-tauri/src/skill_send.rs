//! Menempelkan isi skill ke kotak chat Muse ("Kirim" di Skill Library).
//!
//! Muse memakai textarea controlled React (`textarea[data-hatch-composer-prehydration-input]`
//! di dalam `[data-hatch-composer-root]`). Skrip dijalankan di WebView akun
//! lewat CDP: native value setter + event `input` supaya React tahu nilainya
//! berubah, lalu fokus ke kotak chat. Tidak menekan Enter/kirim — user yang
//! menekan Enter / tombol send sendiri.

use std::time::Duration;
use tauri::{AppHandle, Manager};

#[cfg(windows)]
use serde_json::Value;

const PREFILL_SCRIPT: &str = r#"(() => {
  try {
    if (location.hostname !== 'muse.ai') return JSON.stringify({ ok: false, error: 'not-muse' });
    const root = document.querySelector('[data-hatch-composer-root]');
    const ta = document.querySelector('textarea[data-hatch-composer-prehydration-input]')
      || (root && root.querySelector('textarea'));
    if (!ta || ta.disabled || ta.readOnly) return JSON.stringify({ ok: false, error: 'no-composer' });
    const text = __TEXT__;
    const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set;
    ta.focus();
    if (setter) setter.call(ta, text); else ta.value = text;
    ta.dispatchEvent(new Event('input', { bubbles: true }));
    try { ta.setSelectionRange(text.length, text.length); } catch {}
    return JSON.stringify({ ok: true });
  } catch (err) {
    return JSON.stringify({ ok: false, error: String(err) });
  }
})()"#;

/// Halaman beranda Muse (tanpa path lain) tempat composer chat selalu ada.
fn is_muse_home(url: &str) -> bool {
    let base = url.split(['?', '#']).next().unwrap_or("");
    base == "https://muse.ai/" || base == "https://muse.ai"
}

#[cfg(windows)]
async fn eval_script(view: &tauri::Webview, script: &str) -> Result<Value, String> {
    use ::windows::core::PCWSTR;
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    let (tx, rx) = tokio::sync::oneshot::channel::<String>();
    let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(tx)));
    let slot2 = slot.clone();
    let script = script.to_string();
    let sent = view.with_webview(move |platform| {
        let result: Result<(), String> = (|| unsafe {
            let core = platform.controller().CoreWebView2().map_err(|e| e.to_string())?;
            let params = serde_json::json!({
                "expression": script,
                "awaitPromise": true,
                "returnByValue": true,
            })
            .to_string();
            let method = ::windows::core::HSTRING::from("Runtime.evaluate");
            let params = ::windows::core::HSTRING::from(params);
            let slot = slot2.clone();
            let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
                let out = if hr.is_ok() { json } else { String::new() };
                if let Some(tx) = slot.lock().expect("skill slot poisoned").take() {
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
            if let Some(tx) = slot.lock().expect("skill slot poisoned").take() {
                // Serialize so quotes/backslashes in the OS error string cannot
                // produce a malformed JSON reply.
                let reply = serde_json::json!({ "error": err }).to_string();
                let _ = tx.send(reply);
            }
        }
    });
    if sent.is_err() {
        return Err("with_webview gagal".into());
    }
    let raw = match tokio::time::timeout(Duration::from_secs(5), rx).await {
        Ok(Ok(raw)) => raw,
        _ => return Err("tidak ada jawaban dari halaman".into()),
    };
    let outer: Value = serde_json::from_str(&raw).map_err(|_| "jawaban CDP tidak valid".to_string())?;
    let inner = outer
        .get("result")
        .and_then(|r| r.get("value"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "tidak ada hasil".to_string())?;
    serde_json::from_str::<Value>(inner).map_err(|_| "jawaban skrip tidak valid".to_string())
}

/// Menunggu tab akun siap lalu menempelkan `text` ke kotak chat Muse-nya
/// (prefill saja, tidak mengirim). Gagal dengan pesan jelas bila composer
/// tidak muncul sampai batas waktu.
#[tauri::command]
pub async fn skill_prefill(app: AppHandle, id: String, text: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        let encoded = serde_json::to_string(&text).map_err(|e| e.to_string())?;
        let script = PREFILL_SCRIPT.replace("__TEXT__", &encoded);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(35);
        let mut navigated = false;
        let mut ticks = 0u32;
        loop {
            if tokio::time::Instant::now() >= deadline {
                return Err("kotak chat Muse tidak ditemukan".into());
            }
            let view = app
                .try_state::<crate::tabs::Tabs>()
                .and_then(|tabs| tabs.tab_for(&id))
                .and_then(|tab_id| app.get_webview(&tab_id));
            if let Some(view) = view {
                let url = view.url().map(|u| u.to_string()).unwrap_or_default();
                if crate::tabs::is_muse_host(&url) {
                    if let Ok(reply) = eval_script(&view, &script).await {
                        if reply.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                            return Ok(());
                        }
                    }
                    ticks += 1;
                    // Halaman Muse selain chat (mis. Settings) tidak punya
                    // composer: buka beranda Muse sekali setelah menunggu.
                    if !navigated && ticks >= 10 && !is_muse_home(&url) {
                        if let Ok(home) = "https://muse.ai/".parse() {
                            let _ = view.navigate(home);
                            navigated = true;
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (app, id, text);
        Err("hanya didukung di Windows".into())
    }
}
