# Eksperimen: WebView2 + proxy lokal dari Rust

Tujuan: membuktikan apakah arsitektur Tauri yang direncanakan bisa dipakai.

    satu akun = satu relay lokal 127.0.0.1:<port> (Rust)
                +
    WebView2 milik Tauri diarahkan ke relay itu

Kalau berhasil, tampilan Muse tetap memakai WebView2 bawaan Windows
(ringan, tidak membawa Chromium), dan Rust yang memegang proxy/relay.
Ini pola satu port lokal per akun, hanya bahasa dan framework-nya beda.

## Tahap

1. Relay lokal di Rust (SOCKS5 forwarder) yang meneruskan koneksi ke
   proxy upstream ber-kredensial (HTTP CONNECT / SOCKS5).
2. WebView2 Tauri diarahkan ke `http://127.0.0.1:<port>`.
3. Verifikasi: halaman cek IP di WebView2 harus menampilkan IP keluar
   proxy, bukan IP mesin ini.
4. (Cadangan) Kalau WebView2 tidak bisa diarahkan ke proxy lokal:
   coba `additional_browser_args` (`--proxy-server`) + folder data
   terpisah per akun.

## Hasil

- [x] Relay Rust berjalan di `127.0.0.1:54844`, menerima koneksi SOCKS5.
- [x] `curl --socks5-hostname 127.0.0.1:<port>` → `https://ipwho.is/` = `198.51.100.20 · US · Los Angeles`.
- [x] WebView2 punya 2 koneksi ESTABLISHED ke port relay → webview memang lewat relay.
- [x] Isi halaman di WebView2 (dibaca lewat CDP) = `"ip": "198.51.100.20"`, **bukan** IP mesin ini.

**Kesimpulan: arsitektur terbukti.**

    Rust relay lokal (SOCKS5)  →  proxy berbayar (socks5 + kredensial)
    WebView2 (Tauri) via `--proxy-server=socks5://127.0.0.1:<port>`

Tidak butuh Chromium eksternal. WebView2 bawaan Windows cukup.
Catatan: `--proxy-bypass-list=<-loopback>` dipakai supaya `127.0.0.1`
tidak otomatis mem-bypass proxy (default Chromium melewati localhost).

