# Musecore (Tauri) — catatan build UI

UI React aplikasi ini ada di `ui/` (Vite + React 18 + TypeScript). Rust ada di
`src-tauri/`.

## Build

- `npm run build` menjalankan `tsc --noEmit` lalu `node build-ui.mjs`.
- `build-ui.mjs` membuat bundel di `ui/` dengan nama tetap:
  `ui/assets/app.js`, `ui/assets/app.css`, base `/`, plus `ui/index.html` hasil
  Vite dari template di skrip.
- Nama ber-hash sengaja tidak dipakai: Tauri menyajikan aset dari protokol
  `tauri://localhost`, dan cache HTTP WebView2 bisa tetap menyajikan bundel lama
  walaupun file-nya sudah dihapus (bug ini muncul saat uji langkah 3.5 — layar
  putih karena bundel lama tetap dimuat).
- `ui/assets/` adalah hasil build (tidak di-commit; lihat `.gitignore`). Saat
  checkout baru, jalankan `npm install && npm run build` sebelum `cargo build`.

## Jembatan

`ui/bridge.ts` memasang `window.muse` memakai `invoke`/`listen` Tauri:

- Akun: `accounts_*` (list/add/update/remove/open/open_window/connect/cancel/
  set_proxy/change_proxy).
- Pool: `proxies_*` (list/add/import/update/remove/probe_one/probe_all).
- Setelan: `settings_get/set`; event `settings:changed`.
- Event pool: `pool:entry-changed` (satu entri) dan `pool:probe-progress`
  (`{ id, state, latencyMs, error, negara }` per entri).
- Nama field hasil IPC memakai camelCase dari serde Rust (`berKredensial`,
  `probeTerakhir`, `lockAt`, `dipakaiOleh`, ...); lihat `ui/types.ts`. Command
  proxy mengembalikan `serde_json::Value` agar Tauri tidak mengganti nama field.
- Fitur yang belum ada (tab/split, sleep, notifikasi, update, export JSON lewat
  dialog) di-stub dengan jujur dan tidak digambar sebagai tombol.

## Window utama

Dideklarasikan di `src-tauri/tauri.conf.json` (`app.windows`), bukan dibuat di
`setup`: bila window dibuat programatik, WebView2 membuat webview setelah
navigasi awal masuk antrean dan `index.html` termuat dari cache lama.
