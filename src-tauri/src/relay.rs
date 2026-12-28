//! Local SOCKS5 relay: one per account.
//!
//! Why a local relay at all? WebView2 on Windows has no API to give a single
//! webview its own proxy. What it *can* do is use a proxy that answers on
//! `127.0.0.1`. So each account gets its own relay on localhost, and the relay
//! forwards upstream through that account's proxy (credentials included).
//!
//! Supported upstreams:
//!   - `socks5` with username/password (greeting 0x05 0x02)
//!   - `http`   via `CONNECT host:port` with `Proxy-Authorization: Basic ...`
//!
//! What WebView2 sends us is a plain SOCKS5 handshake with no auth.

use crate::proxy::Upstream;
use std::io;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

const SOCKS_VER: u8 = 0x05;

/// Starts the relay on `127.0.0.1:0` and returns the bound port.
/// The relay runs until `shutdown` flips to `true`.
pub async fn start(upstream: Upstream, shutdown: watch::Receiver<bool>) -> io::Result<u16> {
    start_labeled(upstream, shutdown, "relay").await
}

/// Like `start`, but bytes are metered under `label` (account id / profile).
pub async fn start_labeled(
    upstream: Upstream,
    shutdown: watch::Receiver<bool>,
    label: &str,
) -> io::Result<u16> {
    start_on_labeled(upstream, shutdown, 0, label).await
}

/// Starts the relay on `127.0.0.1:<port>` (`0` = pick a free port) and returns
/// the bound port. Used by the VPS proxy modes (SOCKS5/HTTP) with a fixed
/// local port when the profile asks for one.
pub async fn start_on(upstream: Upstream, shutdown: watch::Receiver<bool>, port: u16) -> io::Result<u16> {
    start_on_labeled(upstream, shutdown, port, "relay").await
}

pub async fn start_on_labeled(
    upstream: Upstream,
    shutdown: watch::Receiver<bool>,
    port: u16,
    label: &str,
) -> io::Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let port = listener.local_addr()?.port();

    tauri::async_runtime::spawn(run(listener, upstream, shutdown, label.to_string()));
    Ok(port)
}

async fn run(listener: TcpListener, upstream: Upstream, mut shutdown: watch::Receiver<bool>, label: String) {
    loop {
        tokio::select! {
            changed = shutdown.changed() => {
                // Sender dropped or shutdown requested: both mean stop.
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let Ok((client, _peer)) = accepted else { continue };
                let up = upstream.clone();
                let label = label.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = handle(client, up, &label).await {
                        eprintln!("relay: connection ended: {e}");
                    }
                });
            }
        }
    }
}

/// One client (WebView2) conversation: SOCKS5 in, upstream out, then pipe.
async fn handle(mut client: TcpStream, upstream: Upstream, label: &str) -> io::Result<()> {
    // --- greeting -----------------------------------------------------------------
    let mut head = [0u8; 2];
    client.read_exact(&mut head).await?;
    if head[0] != SOCKS_VER {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not a SOCKS5 client"));
    }
    let mut methods = vec![0u8; head[1] as usize];
    client.read_exact(&mut methods).await?;
    // We never ask the client for a password: auth happens toward the upstream.
    client.write_all(&[SOCKS_VER, 0x00]).await?;

    // --- request ------------------------------------------------------------------
    let mut req = [0u8; 4];
    client.read_exact(&mut req).await?;
    if req[0] != SOCKS_VER || req[1] != 0x01 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "only CONNECT is supported"));
    }
    let host = match req[3] {
        0x01 => {
            let mut ip = [0u8; 4];
            client.read_exact(&mut ip).await?;
            std::net::Ipv4Addr::from(ip).to_string()
        }
        0x03 => {
            let mut len = [0u8; 1];
            client.read_exact(&mut len).await?;
            let mut name = vec![0u8; len[0] as usize];
            client.read_exact(&mut name).await?;
            String::from_utf8(name).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad host"))?
        }
        0x04 => {
            let mut ip = [0u8; 16];
            client.read_exact(&mut ip).await?;
            std::net::Ipv6Addr::from(ip).to_string()
        }
        _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "bad address type")),
    };
    let mut port_bytes = [0u8; 2];
    client.read_exact(&mut port_bytes).await?;
    let port = u16::from_be_bytes(port_bytes);

    // --- upstream ------------------------------------------------------------------
    match upstream.connect(&host, port).await {
        Ok(mut out) => {
            // SOCKS5 success reply (bound address is uninteresting to the client).
            client
                .write_all(&[SOCKS_VER, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                .await?;
            let (up_bytes, down_bytes) =
                tokio::io::copy_bidirectional(&mut client, &mut out).await?;
            crate::meter::record(label, up_bytes, down_bytes);
            Ok(())
        }
        Err(_) => {
            // Reply 0x05 = connection refused; WebView2 shows its normal error page.
            let _ = client.write_all(&[SOCKS_VER, 0x05, 0x00, 0x01, 0, 0, 0, 0, 0, 0]).await;
            Err(io::Error::other("upstream refused"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dropping the last sender (the app forgetting the relay) must stop the
    /// listener instead of leaving a port behind for the rest of the session.
    #[tokio::test]
    async fn dropping_the_sender_stops_the_listener() {
        let upstream = Upstream {
            kind: crate::proxy::Kind::Socks5,
            host: "127.0.0.1".into(),
            port: 9,
            username: None,
            password: None,
        };
        let (tx, rx) = watch::channel(false);
        let port = start(upstream, rx).await.unwrap();
        assert!(tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok());

        drop(tx);
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert!(
            tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_err(),
            "relay must stop listening once nothing holds its shutdown switch"
        );
    }
}
