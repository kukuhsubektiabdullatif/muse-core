# 🎵 Musecore

<img src="src-tauri/icons/icon.png" width="96" alt="Musecore icon" />

**Kelola banyak akun Muse sekaligus — rapi, aman, dan jalan di Windows.**

[![Version](https://img.shields.io/badge/version-0.3.1-4f8cff?style=flat-square)](https://github.com/noobicore/muse-core/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6?style=flat-square&logo=windows&logoColor=white)](#-unduh)
[![Stack](https://img.shields.io/badge/Tauri%202%20%2B%20Rust%20%2B%20React-2ea44f?style=flat-square&logo=rust&logoColor=white)](#-teknologi)
[![Release](https://img.shields.io/github/v/release/noobicore/muse-core?style=flat-square&color=blue)](https://github.com/noobicore/muse-core/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green?style=flat-square)](LICENSE)

Musecore adalah aplikasi desktop Windows untuk menjalankan **banyak akun
Muse (`muse.ai`)** dalam satu aplikasi: tiap akun punya sesi/login sendiri,
rute jaringan sendiri (proxy pool atau VPS), dan tampilan tab + split view
seperti browser.

> 💙 **Terima kasih untuk [Gemuse](https://github.com/Gebang-Studio/Gemuse-Releases/releases) — inspirasi di balik Musecore.**
> Banyak fitur di sini lahir dari ide dan riset fitur Gemuse: VPS/SSH Tunnel,
> impor Webshare, Slot akun, Monitor sesi, world time per akun, dan lainnya.
> Musecore adalah porting ulang ke **Tauri 2 + Rust** dengan tambahan fitur
> seperti Proxy Pool per akun, Skill Library, Backup & Restore terenkripsi, dan
> pemeriksaan rute sebelum masuk Muse.

---

## ✨ Fitur

### 👤 Multi-akun & Tampilan
- 🧩 **Banyak akun sekaligus** — satu profil WebView2 terisolasi per akun (login tidak saling bocor).
- 🗂️ **Tab + Split view** — beberapa akun terbuka berdampingan dalam grid, drag untuk urut ulang tab, klik kanan untuk menu tab.
- 🖥️ **Jendela terpisah per akun** — buka akun di jendela Muse sendiri bila perlu.
- 🪟 **Sidebar rail** — sembunyikan sidebar menjadi rail ikon 58px supaya area Muse lebih lega.
- 😴 **Tidur / bangunkan akun** — hentikan tab akun untuk hemat RAM tanpa menghapus login.
- 🔔 **Notifikasi Windows + unread badge** — toast saat ada balasan Muse baru, termasuk dari akun yang tidak sedang dibuka (monitor latar).
- 🌐 **Tema gelap / terang / sistem** dan bahasa **Indonesia / English**.

### 🔀 Rute Jaringan: Proxy Pool & VPS
- 🧦 **Proxy Pool per akun** — relay SOCKS5 lokal per akun, kunci IP ke akun tertentu, password proxy disegel DPAPI.
- 📊 **Probe proxy** — cek latensi, negara keluar, status hidup/mati/tag salah, probe satu atau semua dengan progres dan bisa dibatalkan.
- 📥 **Impor massal + impor/ekspor JSON** — laporan baris ditambahkan, duplikat, dan ditolak.
- 🛡️ **VPS / SSH Tunnel** — mode Tunnel SSH, Proxy SOCKS5, Proxy HTTP, dan **VLESS/VMess via Xray-core**.
- 🔑 **Autentikasi VPS lengkap** — password, private key SSH, atau SSH Agent; prompt konfirmasi fingerprint SSH + `known_hosts`.
- 🚧 **Mode "Wajib lewat VPS"** — blokir akun yang terikat VPS saat tunnel profilnya belum online.
- 🔁 **Auto-connect VPS** (default OFF) — sambung otomatis saat aplikasi start, reconnect dengan aman (monitor dihentikan dulu sebelum reconnect).
- ⚡ **Impor Webshare** — API key sekali pakai + kode negara → otomatis jadi profil SOCKS5.
- 🎯 **Rute VPS menang saat online** — saat tunnel putus, akun otomatis kembali ke pool proxy / koneksi langsung.
- 🧪 **Tes koneksi & Tes IP keluar** — di form VPS dan dari detail akun.

### 🌍 World Time & Pemeriksaan Rute
- 🕒 **Zona waktu per akun** — otomatis mengikuti negara rute VPS/proxy, bisa juga dipilih manual.
- 🧭 **Cek rute sebelum masuk Muse** — tampilkan IP keluar, lokasi, zona waktu (jam live + offset UTC), lalu konfirmasi **Buka Muse**.
- 🔄 **Ganti IP** — ganti proxy/VPS/zona waktu akun dari header; proxy baru di-probe dulu dan rollback otomatis kalau tidak terjangkau.

### 🗃️ Slot Akun
- 🎨 **Avatar kustom** — 8 warna pilihan atau foto JPEG (≤ 256 KB, otomatis di-resize).
- 🏷️ **Status manual** — Aktif / Daftar tunggu / Belum login + tombol *Tandai login* / *Tandai belum login*.
- ⭐ **Akun Dipantau (focal)** — satu akun prioritas untuk dipantau.
- 🔎 **Cari, filter, grid/daftar, paginasi** — pencarian Ctrl/Cmd+F, filter status, urut nama/aktivitas/usage, 48 akun per halaman.
- 📇 **Detail slot** — status sesi, aktivitas terakhir, terakhir dibuka, jalur VPS/koneksi, edit nama/warna/foto, dan blokir hapus saat akun sedang terbuka.

### 📡 Monitor Sesi & Usage
- 👀 **Monitor sesi** — layar sendiri berisi urutan aktivitas, filter Semua / Dipantau / Login terdeteksi, pencarian, aksi Buka / Pantau / Detail, paginasi.
- 🫥 **Monitor latar** — akun login yang tidak terbuka tetap dipantau lewat tab tersembunyi.
- 📈 **Usage / quota per akun** — plan, persentase pemakaian, reset berikutnya, dan baris token tambahan, di-refresh otomatis di latar.

### 🧰 Skill Library
- 📚 **Katalog skill prompt** siap pakai (YouTube, copywriting, desain, dan lainnya).
- ✍️ **Skill buatan sendiri** — tambah, edit, hapus, cari, serta **impor/ekspor JSON**.
- 🚀 **Kirim ke Muse** — pilih akun (bisa dicari), lalu teks skill langsung ditempel ke kotak chat Muse (Enter tetap manual).

### 💾 Data & Keamanan
- 🔐 **Backup & restore terenkripsi** — satu file `.musecorebackup` (PBKDF2-SHA256 + AES-256-GCM) berisi akun, proxy + password, profil VPS + secret, private key SSH, `known_hosts`, dan pengaturan.
- ↩️ **Undo restore** — salinan otomatis sebelum restore, bisa dikembalikan satu klik.
- 🛡️ **Rahasia tidak pernah ke UI** — password VPS/proxy hanya dikirim sebagai `hasSecret` / `berKredensial`.
- 🧱 **Data lokal** di `%APPDATA%\id.noobicore.musecore` (tulis atomik, tidak ada data yang dikirim ke server Musecore).
- 🔒 **Validasi ketat** — impor JSON dibatasi ukuran, URL eksternal hanya `http`/`https` via `ShellExecuteW`, backup key SSH tidak bisa keluar dari folder data.

### 🖥️ Integrasi Windows
- 📌 **Tray icon** — tutup jendela tetap hidup di tray; klik shortcut saat tersembunyi memfokuskan jendela yang ada (single-instance).
- 🚀 **Autostart Windows** — toggle di Pengaturan (registry `Run`), otomatis mengecek path exe yang benar.
- 🔗 **Buka tautan di browser default** tanpa shell.

---

## 📥 Unduh

Ambil installer terbaru di halaman **[Releases](https://github.com/noobicore/muse-core/releases/latest)**:

- `Musecore_0.3.1_x64-setup.exe` (Windows x64) — 12.173.189 byte
- SHA256: `E5C4434434199E9A797A41DA5C022240E81B631639B9B2F6784B2196B915A0B0`

Cara pasang:
1. Unduh installer, lalu jalankan.
2. Jika muncul peringatan **Windows SmartScreen** ("Windows protected your PC"),
   klik **More info** → **Run anyway** (installer belum ditandatangani secara
   digital / code signing masih HOLD).
3. Ikuti wizard sampai selesai — Musecore terpasang di
   `%LOCALAPPDATA%\Musecore\musecore.exe`.

Verifikasi file (opsional, di PowerShell):

```powershell
Get-FileHash .\Musecore_0.3.1_x64-setup.exe -Algorithm SHA256
```

> ℹ️ Installer belum ditandatangani secara digital, jadi Windows SmartScreen
> mungkin menampilkan peringatan saat pertama dibuka.

---

## 🧱 Teknologi

| Bagian | Teknologi |
| --- | --- |
| 🦀 Backend | Rust + Tauri 2 |
| ⚛️ UI | React 18 + TypeScript + Vite |
| 🪟 WebView | WebView2 bawaan Windows (tanpa Chromium sendiri) |
| 🧦 Proxy / VPS | Relay SOCKS5 lokal, SSH (`ssh.exe`), Xray-core |
| 🔐 Enkripsi | Windows CNG (DPAPI, PBKDF2-SHA256, AES-256-GCM) |

Versi lama berbasis Electron disimpan terpisah dan tidak diubah.

---

## 🗂️ Struktur Proyek

```text
src-tauri/        kode Rust: akun, tab/window, relay SOCKS5, proxy pool, VPS,
                  tunnel, monitor, usage, notifikasi, tray, backup, settings
ui/               tampilan React (sumber) + hasil build ui/assets/
docs/             catatan progres, rencana fitur, dan catatan build UI
```

---

## 🛠️ Build & Menjalankan

```powershell
npm install
npm run build                              # tsc --noEmit + bundel UI
cargo build --manifest-path src-tauri/Cargo.toml
```

Mode pengembangan UI cepat:

```powershell
npm run tauri dev                          # Vite di localhost:1420
```

Membuat installer NSIS:

```powershell
npx tauri build --bundles nsis
```

Verifikasi:

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npm run build
```

---

## 📚 Dokumentasi

- [docs/CATATAN-FITUR.md](docs/CATATAN-FITUR.md) — catatan fitur & rencana pengembangan
- [docs/PORT-PROGRESS.md](docs/PORT-PROGRESS.md) — progres porting Electron → Tauri
- [docs/UI.md](docs/UI.md) — catatan build UI

---

## 💙 Terima Kasih

Terima kasih khusus untuk **[Gemuse](https://github.com/Gebang-Studio/Gemuse-Releases/releases)** yang menjadi
inspirasi fitur-fitur inti Musecore — VPS/SSH Tunnel, Impor Webshare, Slot
akun, Monitor sesi, world time per akun, dan banyak lagi. 🎉

Dan terima kasih untuk semua pengguna yang sudah mencoba dan melaporkan bug. 🙏

---

## 📄 Lisensi

Musecore dirilis di bawah lisensi **[MIT](LICENSE)**.
