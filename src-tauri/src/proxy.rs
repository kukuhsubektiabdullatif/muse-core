//! Upstream proxy description + the two connection paths (SOCKS5, HTTP CONNECT).

use std::io;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Upper bound for one upstream connection (TCP connect + proxy handshake):
/// a dead proxy or a silent SOCKS/HTTP server must not pin a relay task (or
/// the pool probe) forever.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Socks5,
    Http,
}

#[derive(Clone, Debug)]
pub struct Upstream {
    pub kind: Kind,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
}

impl Upstream {
    /// Opens a tunnel to `target_host:target_port` through the upstream proxy.
    pub async fn connect(&self, target_host: &str, target_port: u16) -> io::Result<TcpStream> {
        // The SOCKS5 domain field is one length byte: a longer target cannot be
        // encoded and would be truncated to a wrong length on the wire.
        if self.kind == Kind::Socks5 && (target_host.is_empty() || target_host.len() > 255) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "socks5: target host must be 1-255 bytes",
            ));
        }
        let mut stream = tokio::time::timeout(
            CONNECT_TIMEOUT,
            TcpStream::connect((self.host.as_str(), self.port)),
        )
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "upstream: connect timeout"))??;
        match self.kind {
            Kind::Socks5 => {
                tokio::time::timeout(
                    CONNECT_TIMEOUT,
                    self.socks5_handshake(&mut stream, target_host, target_port),
                )
                .await
                .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks5: handshake timeout"))??;
            }
            Kind::Http => {
                tokio::time::timeout(
                    CONNECT_TIMEOUT,
                    self.http_connect(&mut stream, target_host, target_port),
                )
                .await
                .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "http: CONNECT timeout"))??;
            }
        }
        Ok(stream)
    }

    async fn socks5_handshake(
        &self,
        s: &mut TcpStream,
        host: &str,
        port: u16,
    ) -> io::Result<()> {
        let wants_auth = self.username.is_some();
        let greeting: &[u8] = if wants_auth { &[0x05, 0x02, 0x00, 0x02] } else { &[0x05, 0x01, 0x00] };
        s.write_all(greeting).await?;

        let mut reply = [0u8; 2];
        s.read_exact(&mut reply).await?;
        if reply[0] != 0x05 {
            return Err(io::Error::other("socks5: bad version from upstream"));
        }

        match reply[1] {
            0x00 => {}
            0x02 if wants_auth => {
                let user = self.username.as_deref().unwrap_or("").as_bytes();
                let pass = self.password.as_deref().unwrap_or("").as_bytes();
                let mut msg = Vec::with_capacity(user.len() + pass.len() + 3);
                msg.push(0x01);
                msg.push(user.len() as u8);
                msg.extend_from_slice(user);
                msg.push(pass.len() as u8);
                msg.extend_from_slice(pass);
                s.write_all(&msg).await?;

                let mut auth = [0u8; 2];
                s.read_exact(&mut auth).await?;
                if auth[1] != 0x00 {
                    return Err(io::Error::other("socks5: upstream rejected credentials"));
                }
            }
            0xff => return Err(io::Error::other("socks5: no acceptable auth method")),
            other => return Err(io::Error::other(format!("socks5: unexpected method {other:#04x}"))),
        }

        // CONNECT with a domain name (ATYP 0x03): the proxy resolves it, so DNS
        // does not leak around the tunnel.
        let mut req = Vec::with_capacity(host.len() + 7);
        req.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, host.len() as u8]);
        req.extend_from_slice(host.as_bytes());
        req.extend_from_slice(&port.to_be_bytes());
        s.write_all(&req).await?;

        let mut reply = [0u8; 4];
        s.read_exact(&mut reply).await?;
        if reply[1] != 0x00 {
            return Err(io::Error::other(format!("socks5: connect failed ({:#04x})", reply[1])));
        }
        // Skip the bound address so the next bytes are the target's.
        let skip = match reply[3] {
            0x01 => 4,
            0x04 => 16,
            0x03 => {
                let mut len = [0u8; 1];
                s.read_exact(&mut len).await?;
                len[0] as usize
            }
            _ => return Err(io::Error::other("socks5: bad bound address")),
        };
        let mut pad = vec![0u8; skip + 2];
        s.read_exact(&mut pad).await?;
        Ok(())
    }

    async fn http_connect(&self, s: &mut TcpStream, host: &str, port: u16) -> io::Result<()> {
        let authority = format!("{host}:{port}");
        let mut req = format!(
            "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nProxy-Connection: keep-alive\r\n"
        );
        if let Some(user) = &self.username {
            let pass = self.password.as_deref().unwrap_or("");
            let token = base64(&format!("{user}:{pass}"));
            req.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
        }
        req.push_str("\r\n");
        s.write_all(req.as_bytes()).await?;

        // Read the status line + headers up to the blank line.
        let mut head = Vec::with_capacity(128);
        let mut byte = [0u8; 1];
        loop {
            if s.read(&mut byte).await? == 0 {
                return Err(io::Error::other("http: upstream closed during CONNECT"));
            }
            head.push(byte[0]);
            if head.ends_with(b"\r\n\r\n") {
                break;
            }
            if head.len() > 8192 {
                return Err(io::Error::other("http: CONNECT reply too long"));
            }
        }
        let text = String::from_utf8_lossy(&head);
        let status = text.lines().next().unwrap_or("");
        // Proper status-line check: `HTTP/1.x 200 ...`. A substring test
        // would accept e.g. `HTTP/1.1 502 ... 200` or a non-HTTP reply.
        let ok = status.starts_with("HTTP/")
            && status.split_whitespace().nth(1) == Some("200");
        if !ok {
            return Err(io::Error::other(format!("http: CONNECT rejected ({status})")));
        }
        Ok(())
    }
}

/// Small base64 for the `Proxy-Authorization` header (no extra crate needed).
fn base64(input: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}
