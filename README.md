# Musecore (versi Tauri)

Versi baru Musecore: **Tauri 2 + Rust**, tampilan memakai WebView2 bawaan
Windows (tidak membawa Chromium sendiri).

Versi lama (Electron) disimpan utuh di `../muse-core-bak` dan **tidak diubah**.

## Struktur

    src-tauri/         kode Rust: akun, window per akun, relay SOCKS5, pool proxy, setelan
    ui/                tampilan React (sumber) + hasil build `ui/assets/`
    docs/              catatan eksperimen, progres port, catatan build UI

## Build / menjalankan

    npm install
    npm run build                 # tsc + bundel UI ke ui/ (nama tetap app.js/app.css)
    cargo build --manifest-path src-tauri/Cargo.toml

Untuk pengembangan UI cepat, `npm run tauri dev` (Vite di `localhost:1420`).
Catatan nama aset dan kenapa tidak ber-hash: `docs/UI.md`.

## Eksperimen proxy

`docs/EXPERIMENT-webview2-proxy.md` — membuktikan satu akun = satu relay
lokal di Rust, dan WebView2 diarahkan ke relay itu.

Kredensial proxy eksperimen dibaca dari environment (tidak masuk repo); set
`MUSE_PROXY_KIND`, `MUSE_PROXY_HOST`, `MUSE_PROXY_PORT`, `MUSE_PROXY_USER`,
`MUSE_PROXY_PASS` lalu jalankan exe. Jendela kedua membuka `https://ipwho.is/`
lewat relay. Di aplikasi normal proxy diambil dari pool (UI "Proxy pool").
