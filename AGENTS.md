---
description: "Aturan wajib Musecore: perbaikan terarah, jangan merusak fitur yang sudah jalan."
---

# Musecore — aturan kerja agen

Aturan ini berlaku untuk semua agen yang bekerja di repo ini (termasuk Google
Antigravity). Tujuan: **hanya memperbaiki masalah yang diminta** tanpa mengubah
perilaku atau fitur lain.

## 1. Batas perubahan (wajib)

- Ubah **hanya file yang langsung diperlukan** untuk perbaikan yang diminta.
  Jangan refactor, rename, reformat, hapus komentar, bersih-bersih kode, atau
  mengubah gaya file lain.
- Jangan menyentuh perubahan yang belum di-commit milik orang lain. Jangan
  `git stash`, `git restore`, `git checkout --`, `git reset`, `git commit`, atau
  `git push` tanpa permintaan eksplisit.
- Jika perbaikan butuh lebih dari sekitar 5 file, perubahan skema data,
  dependency baru, atau file konfigurasi/build: **berhenti dan tanya user dulu**.
- Jangan membuat file scratch/sementara di dalam repo. Jika perlu, pakai folder
  temp dan hapus setelah selesai.

### Dilarang diubah tanpa permintaan eksplisit

- `../muse-core-bak/**` — versi Electron lama, jangan disentuh.
- `%APPDATA%\id.noobicore.musecore\**` — data user nyata (`accounts.json`,
  `pool.json`, `vps.json`, `settings.json`, `sessions`, `known_hosts`).
- `src-tauri/target/**`, `node_modules/**`, `src-tauri/gen/**`.
- `ui/assets/**`, `ui/index.html` — hasil build; dibuat oleh `npm run build`.
- `.git/**`, `.agents/**`, `AGENTS.md`, `GEMINI.md`.
- `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`,
  `src-tauri/Cargo.lock`.
- `src-tauri/tauri.conf.json`, `src-tauri/capabilities/**`,
  `src-tauri/icons/**`, `src-tauri/build.rs`.
- `build-ui.mjs`, `vite.config.ts`, `tsconfig.json`, `.gitignore`.

## 2. Scope tugas

- Sebelum mulai, baca `git status` dan `git diff --stat`. Laporkan jika ada
  perubahan lain yang belum di-commit; jangan menimpanya.
- Jika `.agents/task-scope.json` berisi `allowed`, hanya file yang cocok dengan
  daftar itu yang boleh diubah (lihat `.agents/scope-guard.mjs`).
- Jangan menambah fitur yang tidak diminta, jangan "sekalian memperbaiki" hal
  lain, dan jangan mengubah perilaku default.
- Jika ragu apakah suatu perubahan di luar scope: berhenti dan tanya user.

## 3. Arsitektur singkat

- `src-tauri/src/main.rs` — command IPC Tauri, setup app, single-instance.
- `src-tauri/src/accounts.rs`, `proxies.rs`, `vps.rs`, `settings.rs` — data JSON
  di `%APPDATA%\id.noobicore.musecore`.
- `src-tauri/src/tunnel.rs` — runner tunnel VPS (SSH/SOCKS/HTTP), supervisor,
  reconnect otomatis.
- `src-tauri/src/monitor.rs` — hidden monitor view per akun; `stop_account_and_wait`
  dan `stop_monitors_for_vps` wajib dipanggil sebelum reconnect VPS.
- `src-tauri/src/tray.rs` — tray; `show_main` dipakai untuk reopen dari tray,
  second launch, dan klik akun.
- `src-tauri/src/route.rs` — gate rute (`required`), sinkronisasi rute view.
- `ui/` — React 18 + TypeScript (`App.tsx`, `bridge.ts`, `types.ts`, `i18n.ts`,
  `components/*`). Build UI: `npm run build` (nama aset tetap `ui/assets/app.js`,
  `ui/assets/app.css`; jangan ubah nama/struktur).

## 4. Invariant yang tidak boleh rusak

- Jalur proxy pool per akun tetap jalan; VPS adalah jalur global opsional.
  Saat tunnel VPS `online`, rute VPS menang; saat putus, kembali ke pool/direct.
- `vps.required` memblokir pembukaan akun saat tunnel belum `online`.
- Auto-connect VPS: sumber tunggal `vps.autoConnect` di `vps.json`, **default OFF**.
  Reconnect wajib menghentikan monitor view akun terkait dulu.
- Reopen aplikasi (shortcut saat tersembunyi di tray) harus fokus ke proses yang
  ada, bukan spawn proses/tunnel kedua (single-instance plugin didaftarkan
  pertama di `main.rs`).
- Password/secret VPS & proxy tidak pernah dikirim ke UI (hanya `hasSecret` /
  `berKredensial`).
- Nama field IPC mengikuti camelCase serde Rust (`berKredensial`, `lockAt`,
  `dipakaiOleh`, ...). Command proxy mengembalikan `serde_json::Value`.
- Teks UI baru wajib punya kunci ID dan EN di `ui/i18n.ts`.
- `ui/assets/**` dan `ui/index.html` adalah hasil build, bukan sumber.

## 5. Verifikasi (wajib sebelum lapor selesai)

- Backend Rust berubah: `cargo check --manifest-path src-tauri/Cargo.toml` dan
  `cargo test --manifest-path src-tauri/Cargo.toml`.
- UI berubah: `npm run build` (menjalankan `tsc --noEmit` + bundel UI).
- Laporkan hasil apa adanya; jangan bilang lolos jika belum dijalankan.
- Jangan build/install installer (`npx tauri build`, menjalankan `*-setup.exe`)
  atau menjalankan aplikasi terhadap data user nyata tanpa permintaan eksplisit.
- Jika ada test yang gagal karena perubahanmu, perbaiki; jika gagal karena hal
  lain, laporkan dan jangan ubah test itu.

## 6. Gaya kode

- Ikuti gaya file sekitarnya (penamaan, bahasa komentar Indonesia/Inggris yang
  sudah ada, pola error `Result<_, String>`).
- Komentar singkat menjelaskan "kenapa", bukan "apa".
- Jangan menambah dependency baru tanpa izin user.
