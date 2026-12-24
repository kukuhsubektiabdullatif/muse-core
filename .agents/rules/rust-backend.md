---
trigger: glob
globs: "src-tauri/**/*.rs"
description: "Invariant backend Rust Musecore saat mengubah file src-tauri."
---

# Backend Rust

- Baca `AGENTS.md`. Jangan ubah `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`,
  capabilities, atau icons tanpa izin eksplisit.
- Jangan ubah format `accounts.json`, `pool.json`, `vps.json`, `settings.json`
  atau nama command/field IPC tanpa diminta.
- VPS: rute VPS menang saat online; `required` memblokir akun saat belum online.
- Auto-connect: sumber tunggal `vps.autoConnect` (default OFF). Sebelum reconnect
  VPS wajib `Monitor::stop_monitors_for_vps` / `stop_account_and_wait` agar folder
  profil tidak bentrok. Jangan hapus pemanggilan ini.
- Single-instance plugin harus tetap didaftarkan pertama di `main.rs`; reopen
  lewat `tray::show_main`.
- Rahasia (password VPS/proxy) tidak boleh dikirim ke UI; hanya `hasSecret` /
  `berKredensial`.
- Setelah perubahan: `cargo check --manifest-path src-tauri/Cargo.toml` dan
  `cargo test --manifest-path src-tauri/Cargo.toml`. Laporkan hasil jujur.
