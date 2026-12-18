# Musecore (versi Tauri)

Versi baru Musecore: **Tauri 2 + Rust**, tampilan memakai WebView2 bawaan
Windows (tidak membawa Chromium sendiri).

Versi lama (Electron) disimpan utuh di `../muse-core-bak` dan **tidak diubah**.

## Eksperimen aktif

`docs/EXPERIMENT-webview2-proxy.md` — membuktikan satu akun = satu relay
lokal di Rust, dan WebView2 diarahkan ke relay itu.

## Struktur

    src-tauri/         kode Rust (window, relay SOCKS5, koneksi proxy)
    ui/                tampilan (sementara: placeholder)
    docs/              catatan eksperimen & rencana

## Menjalankan eksperimen

Kredensial proxy dibaca dari environment (tidak masuk repo):

    $env:MUSE_PROXY_KIND="socks5"
    $env:MUSE_PROXY_HOST="198.51.100.10"
    $env:MUSE_PROXY_PORT="26618"
    $env:MUSE_PROXY_USER="..."
    $env:MUSE_PROXY_PASS="..."
    cargo run --manifest-path src-tauri/Cargo.toml

Jendela yang muncul membuka `https://ipwho.is/`. Kalau halaman itu
menampilkan IP keluar proxy (bukan IP mesin ini), arsitektur terbukti.
