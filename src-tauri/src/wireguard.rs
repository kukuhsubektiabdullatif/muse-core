//! Konfigurasi WireGuard (.conf Proton) — persis Android
//! (`VpnTunnel.kt`): validasi [Interface] PrivateKey+Address dan
//! [Peer] PublicKey+Endpoint, normalisasi untuk wireproxy userspace
//! (kunci ganda terakhir menang, AllowedIPs satu baris, MTU 1280,
//! section proxy bawaan dibuang). Kunci tidak pernah dilog/ditampilkan.

use std::collections::HashMap;

pub const MAX_CONF_LEN: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfInfo {
    pub endpoint: String,
    pub address: String,
}

fn valid_key(value: &str) -> bool {
    let body = value.trim_end_matches('=');
    (42..=44).contains(&value.len())
        && value.len() - body.len() <= 2
        && body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/')
}

/// Validasi longgar tapi tegas, sama seperti Android. `None` = bukan
/// .conf WireGuard yang layak.
pub fn parse_conf(text: &str) -> Option<ConfInfo> {
    if text.len() > MAX_CONF_LEN {
        return None;
    }
    let mut section = String::new();
    let (mut private_key, mut address, mut public_key, mut endpoint) =
        (String::new(), String::new(), String::new(), String::new());
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line.trim_matches(['[', ']']).trim().to_lowercase();
            continue;
        }
        let Some(eq) = line.find('=') else { continue };
        if eq == 0 {
            continue;
        }
        let key = line[..eq].trim().to_lowercase();
        let value = line[eq + 1..].trim().to_string();
        match (section.as_str(), key.as_str()) {
            ("interface", "privatekey") => private_key = value,
            ("interface", "address") => address = value,
            ("peer", "publickey") => public_key = value,
            ("peer", "endpoint") => endpoint = value,
            _ => {}
        }
    }
    if !valid_key(&private_key) || !valid_key(&public_key) {
        return None;
    }
    if address.is_empty() || endpoint.is_empty() || !endpoint.contains(':') {
        return None;
    }
    Some(ConfInfo { endpoint, address })
}

/// Endpoint `host:port` -> (host, port); host IPv6 boleh berkurung.
pub fn endpoint_host_port(endpoint: &str) -> (String, u16) {
    let endpoint = endpoint.trim();
    if let Some(rest) = endpoint.strip_prefix('[') {
        if let Some((host, port)) = rest.split_once("]:") {
            return (host.to_string(), port.parse().unwrap_or(51820));
        }
    }
    match endpoint.rsplit_once(':') {
        Some((host, port)) => (host.to_string(), port.parse().unwrap_or(51820)),
        None => (endpoint.to_string(), 51820),
    }
}

/// Normalisasi .conf penyedia untuk wireproxy, port persis Android:
/// komentar + section proxy bawaan dibuang, kunci ganda dalam satu
/// section diambil yang terakhir, AllowedIPs dipaksa satu baris sesuai
/// keluarga alamat interface, MTU 1280 bila belum ada, varian
/// `ipv4_only` membuang alamat/DNS IPv6 untuk percobaan kedua.
pub fn normalize_conf(text: &str, ipv4_only: bool) -> String {
    const DROP: [&str; 6] = [
        "socks5",
        "http",
        "tcpclienttunnel",
        "tcpservertunnel",
        "stdiotunnel",
        "sni",
    ];
    let mut order: Vec<(String, String)> = Vec::new();
    let mut values: HashMap<(String, String), String> = HashMap::new();
    let mut section = String::new();
    let mut has_v6 = false;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line.trim_matches(['[', ']']).trim().to_string();
            continue;
        }
        if DROP.contains(&section.to_lowercase().as_str()) {
            continue;
        }
        let Some(eq) = line.find('=') else { continue };
        if eq == 0 {
            continue;
        }
        let key = line[..eq].trim().to_string();
        let mut value = line[eq + 1..].trim().to_string();
        if key.eq_ignore_ascii_case("Address") || key.eq_ignore_ascii_case("DNS") {
            let parts: Vec<&str> = value
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect();
            if parts.iter().any(|p| p.contains(':')) {
                has_v6 = true;
            }
            if ipv4_only {
                value = parts
                    .iter()
                    .filter(|p| !p.contains(':'))
                    .copied()
                    .collect::<Vec<_>>()
                    .join(", ");
            }
            if value.is_empty() {
                continue;
            }
        }
        let id = (section.to_lowercase(), key.to_lowercase());
        if !values.contains_key(&id) {
            order.push((section.clone(), key.clone()));
        }
        values.insert(id, value);
    }
    let mut out = String::new();
    let mut current = String::new();
    for (sec, key) in &order {
        if key.eq_ignore_ascii_case("AllowedIPs") {
            continue;
        }
        if *sec != current {
            out.push_str(&format!("[{sec}]\n"));
            current = sec.clone();
        }
        let value = &values[&(sec.to_lowercase(), key.to_lowercase())];
        out.push_str(&format!("{key} = {value}\n"));
        if sec.eq_ignore_ascii_case("Interface")
            && key.eq_ignore_ascii_case("Address")
            && !values.contains_key(&("interface".into(), "mtu".into()))
        {
            out.push_str("MTU = 1280\n");
        }
        if sec.eq_ignore_ascii_case("Peer") && key.eq_ignore_ascii_case("Endpoint") {
            out.push_str(if has_v6 && !ipv4_only {
                "AllowedIPs = 0.0.0.0/0, ::/0\n"
            } else {
                "AllowedIPs = 0.0.0.0/0\n"
            });
        }
    }
    out
}

/// Berkas runtime wireproxy: conf ternormalisasi + proxy SOCKS lokal
/// MuseRoom saja (127.0.0.1), tidak ada bind bawaan berkas impor.
pub fn runtime_conf(text: &str, ipv4_only: bool, socks_port: u16) -> String {
    format!(
        "{}\n[Socks5]\nBindAddress = 127.0.0.1:{socks_port}\n",
        normalize_conf(text, ipv4_only).trim_end()
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    // Kunci contoh bentuk Proton (bukan kunci nyata).
    pub const DUMMY_CONF: &str = "\
# Key for dummy
[Interface]
PrivateKey = YAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=
Address = 10.2.0.2/32, 2a07:b944::2:2/128
DNS = 10.2.0.1, 2a07:b944::2:1
[Peer]
PublicKey = HIgo9xNzJMWLKASShiTqIybxZ0U3wGLiUeJ1PKf8ykw=
Endpoint = jp-free-01.protonvpn.net:51820
# For Windows
AllowedIPs = 0.0.0.0/1, 128.0.0.0/1, ::/1, 8000::/1
# For Linux, Android, routers, etc.
AllowedIPs = 0.0.0.0/0, ::/0
PersistentKeepalive = 25
[Socks5]
BindAddress = 0.0.0.0:1080
";

    #[test]
    fn parse_conf_proton_shape() {
        let info = parse_conf(DUMMY_CONF).expect("conf Proton harus terbaca");
        assert_eq!(info.endpoint, "jp-free-01.protonvpn.net:51820");
        assert!(info.address.contains("10.2.0.2"));
        assert_eq!(
            endpoint_host_port(&info.endpoint),
            ("jp-free-01.protonvpn.net".into(), 51820)
        );
        assert!(parse_conf("bukan conf").is_none());
        assert!(parse_conf("[Interface]\nPrivateKey = pendek\n").is_none());
    }

    #[test]
    fn normalize_matches_android_rules() {
        let out = normalize_conf(DUMMY_CONF, false);
        // Kunci ganda AllowedIPs -> satu baris terakhir/keluarga alamat.
        assert_eq!(out.matches("AllowedIPs").count(), 1);
        assert!(out.contains("AllowedIPs = 0.0.0.0/0, ::/0"));
        assert!(out.contains("MTU = 1280"));
        // Section proxy bawaan + komentar dibuang.
        assert!(!out.contains("0.0.0.0:1080"));
        assert!(!out.contains('#'));
        // Varian IPv4: alamat/DNS v6 dibuang, AllowedIPs v4 saja.
        let v4 = normalize_conf(DUMMY_CONF, true);
        assert!(v4.contains("AllowedIPs = 0.0.0.0/0\n"));
        assert!(!v4.contains("2a07"));
        // Runtime hanya membuka SOCKS lokal MuseRoom.
        let runtime = runtime_conf(DUMMY_CONF, false, 25345);
        assert!(runtime.contains("[Socks5]\nBindAddress = 127.0.0.1:25345"));
    }
}
