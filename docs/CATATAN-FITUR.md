# Catatan Fitur MuseRoom Desktop

## 1.2.0 — bersih

- Identifier baru `id.museroom.app`, binary `museroom.exe`, ikon logo
  pintu terverifikasi di CI (hitam-putih, bukan ungu), shortcut lama
  dibersihkan installer.
- Data lama disalin sekali jalan ke folder data baru; folder lama utuh.
  Profil VPN bukan WireGuard dibuang saat muat; WireGuard tetap jalan.
- VPN hanya WireGuard tempel/pilih `.conf` Proton persis Android,
  `wireproxy` terpin sama dengan Android, dibangun dari sumber di CI.
- Cadangan hanya `.mrbak` kompatibel Android dua arah, termasuk profil
  VPN sungguhan (ekspor membuka segel `.conf`, impor membuat profil).
- Kartu Monitoring/VPN klik: detail per grup + edit/rename/rekey/hapus.
- Grid kartu dashboard sesuai mockup konsep 3.

## Sebelumnya

- 1.1.x: Grid kartu dashboard, detail grup Webshare, form WireGuard,
  i18n ID/EN, regenerasi ikon di CI.
- 1.0.x: dashboard kartu awal, proxy Webshare per akun, notifikasi
  Windows, cadangan `.mrbak`, tray.
