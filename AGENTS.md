# AGENTS.md — MuseRoom Desktop

Aturan kerja repo MuseRoom desktop (Windows, Tauri 2 + React). Pasangan
Android ada di repo MuseRoom Android; perilaku VPN dan format cadangan
`.mrbak` harus tetap sama persis dengan Android.

## Identitas

- Nama: **MuseRoom**, versi di `package.json` / `src-tauri/Cargo.toml` /
  `src-tauri/tauri.conf.json` harus selalu sama.
- Identifier: `id.museroom.app`. Binary: `museroom.exe`.
- Ikon: logo pintu hitam-putih dari `ui/door-icon.b64.txt`, diregenerasi
  saat `npm run build` dan diverifikasi `tools/verify-icon.mjs` di CI.
  Jangan commit ikon ungu/ikon lain.
- Nama lama aplikasi hanya boleh muncul di dua tempat yang memang
  membersihkannya: konstanta migrasi data lama di `src-tauri/src/migrate.rs`
  (+ nama autostart lama di `main.rs`) dan hook NSIS penghapus shortcut
  lama di `src-tauri/nsis-hooks.nsh`. Di luar itu, jangan.

## Batas fitur

- VPN hanya **WireGuard**: tempel/pilih file `.conf` (mis. Proton),
  persis Android. Tidak ada mode tunnel lain.
- `wireproxy` dibangun CI dari `windtf/wireproxy` terpin
  `e00074911d2e8b23bac6b74703fa1a2b522cff2b` (sama dengan Android).
  Ganti pin hanya bersama Android, dengan smoke configtest bentuk Proton.
- Cadangan hanya `.mrbak` (envelope Android: PBKDF2 210k + AES-256-GCM).
  Ekspor/impor harus membawa profil VPN WireGuard sungguhan.
- Dashboard adalah Grid kartu (mockup konsep 3): jangan ubah tata letak,
  ukuran, radius, atau warna menyimpang dari mockup tanpa persetujuan.
  Kartu Monitoring/VPN klik membuka detail per grup/profil dengan
  edit/rename/rekey/hapus.
- Rahasia (`.conf`, API key, kata sandi cadangan) tersegel DPAPI, tidak
  pernah dilog, ditampilkan, atau dikirim ke mana pun.

## Verifikasi

- `npm run build` (tsc + bundel + regenerasi ikon) dan
  `cargo test --manifest-path src-tauri/Cargo.toml` harus hijau.
- Rilis dibuktikan CI Windows hijau **dan** pemasangan menimpa di PC
  pengguna (ikon pintu, shortcut lama hilang, data termigrasi tampil,
  kartu klik detail/edit, impor `.conf` Proton dengan IP keluar sesuai
  negara, chat termuat). CI hijau saja bukan bukti akhir.
