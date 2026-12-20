//! Shared secret sealing: DPAPI (`CryptProtectData`, current user) as
//! `enc:<base64>`, the same format Electron's `safeStorage` writes; legacy
//! `plain:<base64>` is still read and used as fallback when DPAPI is
//! unavailable.
//!
//! Used by the proxy pool (`proxies.rs`, `pool.json`) and the VPS profiles
//! (`vps.rs`, `vps.json`). Secrets never leave this module in clear text
//! towards the UI.

/// Encrypts a password for `pool.json` / `vps.json`. On Windows this is DPAPI
/// (`CryptProtectData`, current user) stored as `enc:<base64>` — the same
/// format Electron's `safeStorage.encryptStringAsync` writes. When DPAPI is
/// unavailable, falls back to the tagged `plain:<base64>` Electron also uses
/// so the value is at least clearly not sealed. Empty password stores nothing.
pub fn seal(plain: &str) -> Option<String> {
    if plain.is_empty() {
        return None;
    }
    #[cfg(windows)]
    {
        if let Some(blob) = dpapi_protect(plain.as_bytes()) {
            return Some(format!("enc:{}", b64_encode(&blob)));
        }
    }
    Some(format!("plain:{}", b64_encode(plain.as_bytes())))
}

/// Decrypts a stored password: `enc:<base64>` (DPAPI, Windows) or the legacy
/// `plain:<base64>`.
pub fn unseal(stored: &str) -> Option<String> {
    if let Some(encoded) = stored.strip_prefix("enc:") {
        #[cfg(windows)]
        {
            let blob = b64_decode(encoded)?;
            let plain = dpapi_unprotect(&blob)?;
            return String::from_utf8(plain).ok();
        }
        #[cfg(not(windows))]
        {
            let _ = encoded;
            return None;
        }
    }
    let encoded = stored.strip_prefix("plain:")?;
    String::from_utf8(b64_decode(encoded)?).ok()
}

/// DPAPI protect (current-user scope, no UI prompt): the Windows counterpart
/// of Electron's `safeStorage.encryptStringAsync`.
#[cfg(windows)]
pub fn dpapi_protect(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok.is_err() || output.pbData.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as *mut core::ffi::c_void)));
    }
    Some(bytes)
}

/// DPAPI unprotect (current-user scope). Accepts blobs written by Electron's
/// `safeStorage` too (same `CryptProtectData`, no extra entropy).
#[cfg(windows)]
pub fn dpapi_unprotect(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    if data.is_empty() {
        return None;
    }
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok.is_err() || output.pbData.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as *mut core::ffi::c_void)));
    }
    Some(bytes)
}

pub fn b64_encode(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn b64_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0;
    for c in input.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        } as u32;
        buffer = (buffer << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip() {
        for sample in [&b""[..], b"a", b"rahasia", b"musecore-vps-secret"] {
            assert_eq!(b64_decode(&b64_encode(sample)).as_deref(), Some(sample));
        }
        assert_eq!(b64_decode("bukan base64!"), None);
    }

    #[test]
    fn seal_roundtrip_and_legacy_plain() {
        let sealed = seal("rahasia").unwrap();
        #[cfg(windows)]
        assert!(sealed.starts_with("enc:"), "DPAPI seals on Windows: {sealed}");
        assert!(!sealed.contains("rahasia"));
        assert_eq!(unseal(&sealed).as_deref(), Some("rahasia"));

        let legacy = format!("plain:{}", b64_encode(b"lama"));
        assert_eq!(unseal(&legacy).as_deref(), Some("lama"));
        assert_eq!(seal(""), None);
        assert_eq!(unseal("enc:AAAA"), None);
        assert_eq!(unseal("lain"), None);
    }
}
