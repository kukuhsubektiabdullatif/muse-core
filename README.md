# MuseRoom (Desktop Windows)

MuseRoom adalah ruang kerja multi-akun Muse di Windows: banyak akun Muse
dalam satu aplikasi, tiap akun dengan sesi, proxy, dan jalur VPN-nya sendiri.
Pasangannya adalah MuseRoom Android; cadangan `.mrbak` bisa dipertukarkan
antara PC dan HP.

Versi saat ini: **1.2.0** · identifier `id.museroom.app` · binary
`museroom.exe` · ikon logo pintu hitam-putih.

## Fitur

- **Grid kartu dashboard**: beranda kartu akun (avatar, status bangun/tidur,
  jalur, IP keluar terakhir, pemakaian data hari ini, tombol Buka chat),
  kepala chat sempit dengan strip avatar untuk pindah akun.
- **Kartu Monitoring & VPN bisa diklik**: Monitoring membuka detail per grup
  Webshare (sisa, terpakai, kuota, reset, daftar proxy) dengan segarkan,
  edit nama grup, ganti API key, dan hapus grup. VPN membuka daftar profil
  WireGuard dengan status, hubungkan/putuskan, edit, dan hapus.
- **Proxy Webshare per akun**: tempel API key, kuota grup dipantau dari
  Webshare resmi; satu akun satu jalur (proxy, VPN, atau langsung).
- **VPN WireGuard persis Android**: tempel atau pilih file `.conf` Proton
  VPN. Mesinnya `wireproxy` yang dibangun CI dari sumber terpin yang sama
  dengan Android (`windtf/wireproxy` @
  `e00074911d2e8b23bac6b74703fa1a2b522cff2b`). Isi `.conf` tersegel DPAPI,
  tidak pernah tampil di UI/log.
- **Cadangan `.mrbak`**: satu berkas terenkripsi kata sandi (PBKDF2 +
  AES-256-GCM), kompatibel MuseRoom Android dua arah, termasuk profil VPN.
  Sesi login tidak ikut; login sekali lagi sesudah impor.
- **Notifikasi Windows**: persetujuan (Izinkan/Selalu izinkan/Tolak),
  pekerjaan selesai, balasan belum terbaca.
- Zona waktu & bahasa per akun mengikuti negara jalur, bisa manual.
- Tutup jendela = sembunyi ke tray; keluar penuh dari menu tray.

## Migrasi dari versi lama

1.2.0 memakai folder data baru (`id.museroom.app`). Pada jalan pertama,
data lama **disalin** ke folder baru (folder lama dibiarkan utuh), lalu
profil VPN lama yang bukan WireGuard dibuang dan profil WireGuard tetap
bisa dipakai. Shortcut lama di desktop/Start Menu dibersihkan installer;
pasang menimpa versi lama, tidak perlu uninstall.

## Build

CI Windows (`.github/workflows/build-windows.yml`) adalah jalur rilis:
build wireproxy terpin + smoke, build frontend (ikon logo pintu
diregenerasi dari `ui/door-icon.b64.txt` dan diverifikasi hitam-putih,
bukan ungu, oleh `tools/verify-icon.mjs`), `cargo test`, lalu installer
NSIS/MSI dengan ikon exe diverifikasi lagi.

Lokal (Windows): `npm ci`, sediakan `src-tauri/wireproxy.exe` dari sumber
terpin di atas, lalu `npm run build` dan `npx tauri build`.

## Struktur

- `ui/` — React + TypeScript (dashboard Grid, dialog, i18n ID/EN).
- `src-tauri/src/` — backend Rust/Tauri 2: akun, proxy pool + relay,
  tunnel WireGuard (`tunnel.rs` + `wireguard.rs`), cadangan `.mrbak`
  (`backup.rs`), migrasi data (`migrate.rs`), notifikasi, tray.
- `tools/verify-icon.mjs` — verifikasi warna ikon di CI.

Lisensi MIT (lihat `LICENSE`).
