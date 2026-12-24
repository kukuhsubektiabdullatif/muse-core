---
trigger: manual
description: "Checklist verifikasi dan batas akhir sebelum melapor selesai di Musecore."
---

# Checklist sebelum lapor selesai

1. Jalankan `git diff --stat` dan pastikan hanya file yang relevan dengan
   perbaikan yang berubah; tidak ada file scratch/sementara tertinggal.
2. Backend berubah → `cargo check --manifest-path src-tauri/Cargo.toml` dan
   `cargo test --manifest-path src-tauri/Cargo.toml` lolos (kecuali peringatan
   dead_code lama `reload_account`).
3. UI berubah → `npm run build` lolos (`tsc --noEmit` + bundel).
4. Tidak ada perubahan pada path terproteksi di `AGENTS.md`.
5. Laporkan: file yang diubah, akar masalah, perbaikan, perintah verifikasi dan
   hasilnya, serta hal yang belum diuji. Jangan mengklaim sudah diuji manual
   jika belum.
