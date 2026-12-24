---
trigger: always_on
description: "Batasan scope Musecore: hanya ubah file untuk perbaikan yang diminta."
---

# Scope guard

- Ikuti `AGENTS.md` di root repo.
- Hanya edit file yang diperlukan untuk perbaikan yang diminta; jangan refactor,
  rename, reformat, atau menyentuh file lain.
- Jangan ubah path terproteksi, dependency, konfigurasi build, skema data, atau
  nama command/field IPC tanpa izin eksplisit user.
- Jika butuh perubahan di luar scope: berhenti dan tanya user.
- Jangan commit, push, stash, reset, menjalankan installer, atau membangun
  installer tanpa diminta.
