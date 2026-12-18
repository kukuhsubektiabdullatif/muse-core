# Port dari Electron ke Rust — progres

Versi Electron disimpan utuh di `../muse-core-bak` dan tidak diubah.

## Sudah dipindah

| # | Fitur | Di Electron | Di Rust | Status |
|---|-------|-------------|---------|--------|
| 1 | Simpan akun (`accounts.json`) | `src/main/accounts.ts` | `src-tauri/src/accounts.rs` | **selesai + teruji** |
| 2 | Window Muse per akun + profil terisolasi | `src/main/windows.ts` | `src-tauri/src/windows.rs` | **selesai + teruji** |

### Detail #1 — penyimpanan akun

- Lokasi data: `%APPDATA%\id.noobicore.musecore\accounts.json`.
- Bentuk record sama dengan versi Electron (`accounts.json` bisa dibaca silang).
- Field yang belum ada di file lama diisi default (`Account::backfill`).
- Akun dengan `siap = false` **tidak tampil** di daftar, sama seperti Electron.
- Partition per akun menjadi nama folder profil WebView2: `muse-<id>`.
- Command IPC: `accounts_list`, `accounts_add`, `accounts_update`, `accounts_remove`.

Bukti uji (dijalankan lewat IPC nyata di aplikasi yang berjalan):

- tambah akun → tertulis ke disk, tidak muncul di daftar (`siap=false`)
- konfirmasi + ubah label + unread → daftar berisi 1 akun
- restart aplikasi → data tetap ada
- hapus akun → `[]` di memori dan di disk
- `cargo test --bins` → 3 test lolos (unik id, persistensi, akun belum konfirmasi tersembunyi)

## Berikutnya (urutan usulan)

2. Window per akun + folder profil WebView2 (isolasi login) — **selesai, lihat #2 di bawah**
3. Relay proxy per akun tersambung ke akun (dari env menjadi data akun)
4. Pool proxy (`proxies.ts`, ±27 KB — bagian terbesar)
5. Lock account↔proxy + aturan hapus
6. Probe proxy (latency, negara keluar, penyebab gagal)
7. Tab / split view
8. Notifikasi, tray, autostart
9. UI React dipindah ke `ui/`

### Detail #2 — window per akun

- Satu window Muse per akun, dibuka lewat `accounts_open`.
- Folder profil sendiri: `%APPDATA%\id.noobicore.musecore\sessions\muse-<id>\`
  (pengganti `partition: persist:muse-<id>` milik Electron).
- Nama window: `muse-<id>-<n>`; buka ulang akun yang sama = fokuskan yang ada,
  tidak membuat duplikat.
- Window ditutup → label dilepas dan relay akun dihentikan (`on_window_event`).
- Command: `accounts_open`, `accounts_open_windows`, `accounts_close`.
- Izin window diatur di `capabilities/default.json`.

Bukti uji (aplikasi berjalan, lewat IPC):

- Buka akun → window `muse-<id>-1` terbuka, folder profil `muse-<id>` dibuat.
- Isi folder setelah beberapa detik: **288 file, ~12 MB**, berisi Code Cache
  `muse.ai` → halaman Muse benar-benar termuat di WebView2.
- Dua akun → dua window, dua folder berbeda, tidak berbagi.
- Buka ulang akun yang sama → label sama (fokus, bukan duplikat).
- `accounts_close` → window akun itu hilang, akun lain tetap terbuka.
