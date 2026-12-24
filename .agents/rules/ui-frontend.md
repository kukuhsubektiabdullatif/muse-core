---
trigger: glob
globs: "ui/**/*.ts, ui/**/*.tsx, ui/**/*.css"
description: "Invariant UI React Musecore saat mengubah file ui/."
---

# Frontend UI

- Baca `AGENTS.md`. Jangan edit `ui/index.html` atau `ui/assets/**` (hasil build).
- Jangan ubah `package.json`, `vite.config.ts`, `tsconfig.json`, atau
  `build-ui.mjs` tanpa izin eksplisit.
- Teks UI baru: tambahkan kunci di `ui/i18n.ts` untuk **ID dan EN**; jangan
  hardcode satu bahasa.
- IPC baru/ubah: update `ui/bridge.ts` dan `ui/types.ts`; field mengikuti
  camelCase dari serde Rust.
- Pertahankan tema gelap/terang dan perilaku fitur lain.
- Auto-connect VPS: jangan tampilkan `RouteCheckModal` saat
  `vps.autoConnect && account.vpsId`; perilaku akun lain tetap.
- Setelah perubahan: `npm run build` (tsc + bundel UI). Jangan jalankan installer
  atau aplikasi terhadap data user tanpa diminta.
