# Musecore (versi Tauri)

Versi baru Musecore: **Tauri 2 + Rust**, tampilan memakai WebView2 bawaan
Windows (tidak membawa Chromium sendiri). Versi saat ini: **v0.3.0**.

Versi lama (Electron) disimpan utuh di `../muse-core-bak` dan **tidak diubah**.

## Struktur

    src-tauri/         kode Rust: akun, window per akun, relay SOCKS5, pool proxy, setelan
    ui/                tampilan React (sumber) + hasil build `ui/assets/`
    docs/              progres port, catatan build UI

## Build / menjalankan

    npm install
    npm run build                 # tsc + bundel UI ke ui/ (nama tetap app.js/app.css)
    cargo build --manifest-path src-tauri/Cargo.toml

Untuk pengembangan UI cepat, `npm run tauri dev` (Vite di `localhost:1420`).
Catatan nama aset dan kenapa tidak ber-hash: `docs/UI.md`.
