# Port dari Electron ke Rust — progres

Versi Electron disimpan utuh di `../muse-core-bak` dan tidak diubah.

## Sudah dipindah

| # | Fitur | Di Electron | Di Rust | Status |
|---|-------|-------------|---------|--------|
| 1 | Simpan akun (`accounts.json`) | `src/main/accounts.ts` | `src-tauri/src/accounts.rs` | **selesai + teruji** |
| 2 | Window Muse per akun + profil terisolasi | `src/main/windows.ts` | `src-tauri/src/windows.rs` | **selesai + teruji** |
| 3 | Proxy tersambung ke akun (minimal) | `src/main/proxies.ts` | `src-tauri/src/proxies.rs` | **selesai + teruji** |
| 3.5 | UI React pindah ke `ui/` (shell + jembatan) | `src/renderer/` + `src/preload/index.ts` | `ui/` (`bridge.ts`, `App.tsx`, `components/`) | **selesai + teruji (sebagian)** |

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

## Langkah 3.5 - UI React pindah ke `ui/` (shell + jembatan, fitur aktif saja)

Tujuan: jendela utama terlihat seperti versi Electron; semua yang sudah ada di
Rust dipakai lewat `window.muse`; fitur yang belum ada tampil tapi nonaktif.

**Yang sudah jalan di UI:**

- Sidebar akun: tambah (+ popup koneksi), klik buka Muse di jendela akun,
  rename (dobel klik / ikon ✎), hapus (konfirmasi, profil ikut dihapus bersih),
  tombol "buka di jendela".
- Popup koneksi: pilih proxy dari pool + kunci IP; atau "Tanpa proxy".
- Ganti IP dari area konten (popup `ChangeProxyModal`), termasuk rollback bila
  proxy baru tidak terjangkau.
- Panel pool proxy: tabel (host/port/skema/negara/status/kunci/pemegang/probe
  terakhir), filter negara+status, cari host, import massal dengan laporan
  baris ditolak/duplikat, probe satu / probe semua dengan progres per entri,
  edit tag negara (manual / auto), kunci per akun, hapus (ditolak bila dipakai).
- Pengaturan: tema (gelap/terang/sistem), bahasa (id/en), notifikasi
  (tersimpan; toast belum ada), versi aplikasi. Perubahan langsung berlaku.
- Tema + bahasa diterapkan saat start dari `settings.json`.

**Belum aktif (sengaja diminimalkan, bukan tombol mati):**

- Tab bar, split view, toolbar navigasi, sleep akun, chip proxy per view:
  belum ada di jendela utama karena Muse masih di jendela sendiri (langkah 7).
- Notifikasi toast, tray, autostart (langkah 8).
- Export/import JSON lewat dialog file: belum ada (pesan jujur "canceled").
- Auto-update: OFF; badge update di sidebar tidak digambar.

**Bug yang ketemu saat uji dan sudah diperbaiki:**

1. **Window utama dibuat di `setup`.** WebView2 membuat webview setelah
   navigasi awal masuk antrean, sehingga `index.html` yang termuat adalah
   salinan lama dari cache HTTP. Sekarang window utama dideklarasikan di
   `tauri.conf.json` (`app.windows`) dan dibuat Tauri.
2. **Bundel UI ber-hash di cache WebView2.** Aset Tauri (protokol
   `tauri://localhost`) di-cache per URL; bundel lama tetap disajikan walau
   file-nya sudah dihapus. Sekarang nama file tetap: `ui/assets/app.js`,
   `ui/assets/app.css` (lihat `build-ui.mjs`).
3. **Nama field IPC beda.** Tauri mengubah nama field hasil command yang
   tipenya struct/asli (`berKredensial`, `probeTerakhir`, `lockAt`, ...), tapi
   tidak untuk `serde_json::Value`. Command proxy (`add/import/update`) kini
   mengembalikan `serde_json::Value`, dan `types.ts` memakai nama camelCase
   yang benar-benar dikirim.
4. **Jendela akun kosong.** `WebviewWindowBuilder::build` dijalankan dari task
   async command, jadi window ada tapi webview tidak pernah dimuat. Sekarang
   `accounts_open_window` menjadwalkannya lewat `run_on_main_thread`.
5. **Probe jaringan di thread UI.** `accounts_change_proxy` / probe memanggil
   `TcpStream::connect` dengan `.await` dari thread utama; berpotensi UI beku.
   Sama, dijadwalkan ke `async_runtime`.
6. **Profil baru gagal dibuka (`0x8007139F`).** `wait_profile_released` hanya
   memeriksa lockfile; profil baru belum punya `EBWebView`, jadi window dibuka
   terlalu dini. Sekarang menunggu folder `EBWebView` ada.
7. **Panel pool crash saat baris dirender.** `lockHint` bukan fungsi; memanggil
   `.map` pada undefined mematikan seluruh root React. Diperbaiki + semua
   render list diberi guard.

Bukti uji (aplikasi nyata, klik UI lewat CDP, proxy berbayar):

- Import 1 proxy dengan kredensial → `berKredensial: true`, password tidak
  terkirim ke UI.
- Probekan tombol ⟳ → exit `198.51.100.20 · US`, 1355 ms, status "dipegang".
- Tambah akun → popup → pilih proxy → konfirmasi → akun muncul, window
  "Muse - Akun 1" terbuka dengan `--proxy-server=socks5://127.0.0.1:<relay>`
  dan `--proxy-bypass-list=<-loopback>` di profil sendiri.
- Ganti IP → "langsung (tanpa proxy)" → hint berubah, pool melepas entri.
- Tema terang + bahasa Indonesia langsung berubah (termasuk dialog pengaturan);
  dikembalikan ke gelap/English.
- Hapus akun → daftar kosong, folder `sessions\muse-<id>` hilang.
- `cargo test --bins` → 18 test lolos (1 baru: argumen relay).
- `tsc --noEmit` bersih; `node build-ui.mjs` sukses.

## Berikutnya (urutan usulan)

2. Window per akun + folder profil WebView2 (isolasi login) — **selesai, lihat #2 di bawah**
3. Relay proxy per akun tersambung ke akun (dari env menjadi data akun)
4. Pool proxy (`proxies.ts`, ±27 KB — bagian terbesar)
5. Lock account↔proxy + aturan hapus
6. Probe proxy (latency, negara keluar, penyebab gagal)
7. Tab / split view
8. Notifikasi, tray, autostart
9. UI React dipindah ke `ui/` — **selesai di langkah 3.5 (shell + jembatan)**

Status akhir langkah 3.5 (semua di atas sudah tercakup):

- Pool proxy penuh, lock account↔proxy, aturan hapus: **selesai** (langkah 3.5).
- Probe proxy (latensi, negara keluar, penyebab gagal): **selesai**.
- Tab / split view, sleep akun, chip proxy per view: **belum** (langkah 7).
- Notifikasi toast, tray, autostart: **belum** (langkah 8).
- Export/import JSON lewat dialog file: **belum**.
- Auto-update: **OFF** (keputusan), code signing **HOLD**.
- Enkripsi password proxy (DPAPI): **belum**, masih `plain:<base64>` di `pool.json`.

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

### Detail #3 — proxy tersambung ke akun (versi minimal)

Sengaja baru sebagian: cukup supaya satu akun benar-benar keluar lewat proxy.
Probe, lock, export/import, dan enkripsi password masuk langkah berikutnya.

- Data: `%APPDATA%\id.noobicore.musecore\pool.json` (array `ProxyEntry`).
- Field: `id, host, port, skema (http/https/socks5), user, passEnc, negara, dipakai`.
- Account tetap memakai `proxyId` yang sudah ada sejak langkah 1.
- Satu host:port hanya boleh ada sekali di pool.
- Password **tidak pernah** dikirim ke UI: `ProxyView` hanya memberi `berKredensial`.
  Untuk sekarang disimpan `plain:<base64>`; enkripsi DPAPI menyusul.
- Command: `proxies_list`, `proxies_add`, `proxies_remove`, `accounts_set_proxy`.
- `proxies_remove` otomatis melepas proxy dari akun yang memakainya (tidak ada
  akun yang menunjuk proxy hilang).
- `accounts_set_proxy` = pasang/lepas proxy + buka ulang window akun lewat relay
  baru. Folder profil sama, jadi login tidak hilang.

Dua bug yang ketemu saat uji dan sudah diperbaiki:

1. **Reopen gagal `0x8007139F`.** Window lama ditutup lalu langsung dibuka; WebView2
   masih memegang lock profil. Sekarang `windows.wait_profile_released()` menunggu
   `EBWebView\lockfile` lepas (maks 5 detik) sebelum membuka ulang.
2. **Relay bocor.** Menutup window hanya membuang `watch::Sender`; relay tidak
   pernah menerima `true`, jadi port tetap listen dan koneksi ke proxy tetap hidup.
   Sekarang `forget()` mengirim sinyal stop eksplisit, dan loop relay berhenti juga
   saat channel tertutup.

Bukti uji (aplikasi berjalan, lewat IPC, proxy berbayar):

- `proxies_add` → tersimpan, daftar tidak memuat password (`berKredensial: true`).
- `accounts_set_proxy` → `dipakai` terisi id akun.
- Buka akun dengan proxy → relay listen di `127.0.0.1:<port>`, **20 koneksi** ke
  `198.51.100.10:26618` (exit US), cache profil Muse tumbuh ~9.5 MB.
- Pasang → lepas → pasang proxy berulang tanpa error window.
- Hitung relay (port listen milik proses): mulai 0 → buka 1 → **1** → tutup → **0**
  → buka lagi → **1** → lepas proxy → **0**.
- Hapus proxy saat dipakai akun → `proxyId` akun jadi `null`.
- `cargo test --bins` → 7 test lolos (4 baru untuk pool proxy).

