# Port dari Electron ke Rust — progres

Versi Electron disimpan utuh di `../muse-core-bak` dan tidak diubah.

## Sudah dipindah

| # | Fitur | Di Electron | Di Rust | Status |
|---|-------|-------------|---------|--------|
| 1 | Simpan akun (`accounts.json`) | `src/main/accounts.ts` | `src-tauri/src/accounts.rs` | **selesai + teruji** |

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

2. Window per akun + folder profil WebView2 (isolasi login)
3. Relay proxy per akun tersambung ke akun (dari env menjadi data akun)
4. Pool proxy (`proxies.ts`, ±27 KB — bagian terbesar)
5. Lock account↔proxy + aturan hapus
6. Probe proxy (latency, negara keluar, penyebab gagal)
7. Tab / split view
8. Notifikasi, tray, autostart
9. UI React dipindah ke `ui/`
