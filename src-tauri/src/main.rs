//! Experiment harness: prove that a Tauri WebView2 window can exit through a
//! per-account proxy via our local Rust relay.
//!
//! Proxy credentials come from the environment so they never live in git:
//!   MUSE_PROXY_KIND=socks5|http
//!   MUSE_PROXY_HOST=1.2.3.4
//!   MUSE_PROXY_PORT=1080
//!   MUSE_PROXY_USER=...   (optional)
//!   MUSE_PROXY_PASS=...   (optional)
//!   MUSE_CHECK_URL=...    (default https://ipwho.is/)

mod proxy;
mod relay;

use proxy::{Kind, Upstream};
use tauri::Manager;
use tauri::webview::WebviewWindowBuilder;
use tokio::sync::watch;

#[derive(serde::Serialize)]
struct RelayInfo {
    port: u16,
    upstream: String,
}

#[tauri::command]
fn upstream_summary(state: tauri::State<'_, RelayInfo>) -> RelayInfo {
    RelayInfo {
        port: state.port,
        upstream: state.upstream.clone(),
    }
}

fn upstream_from_env() -> Upstream {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let kind = match env("MUSE_PROXY_KIND").unwrap_or_else(|| "socks5".into()).as_str() {
        "http" => Kind::Http,
        _ => Kind::Socks5,
    };
    Upstream {
        kind,
        host: env("MUSE_PROXY_HOST").expect("MUSE_PROXY_HOST is required"),
        port: env("MUSE_PROXY_PORT").expect("MUSE_PROXY_PORT is required").parse().expect("port must be a number"),
        username: env("MUSE_PROXY_USER"),
        password: env("MUSE_PROXY_PASS"),
    }
}

fn main() {
    let upstream = upstream_from_env();
    let (tx, rx) = watch::channel(false);

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![upstream_summary])
        .setup(move |app| {
            // Start the relay inside Tauri's runtime so it shares the process.
            let port = tauri::async_runtime::block_on(relay::start(upstream.clone(), rx))?;
            let summary = RelayInfo {
                port,
                upstream: format!("{}:{} ({:?})", upstream.host, upstream.port, upstream.kind),
            };
            println!("[experiment] relay listening on 127.0.0.1:{port}");
            app.manage(summary);

            // The whole point: WebView2 gets a proxy that answers on localhost.
            let check = std::env::var("MUSE_CHECK_URL")
                .unwrap_or_else(|_| "https://ipwho.is/".into());
            let proxy_arg =
                format!("--proxy-server=socks5://127.0.0.1:{port} --proxy-bypass-list=<-loopback>");

            WebviewWindowBuilder::new(app, "muse", tauri::WebviewUrl::External(check.parse()?))
                .title("Musecore — proxy experiment")
                .inner_size(960.0, 700.0)
                .additional_browser_args(&proxy_arg)
                .build()?;

            // Keep the sender alive for the process lifetime (shutdown on exit).
            std::mem::forget(tx);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start Musecore experiment");
}
