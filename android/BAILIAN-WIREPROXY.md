# Bailian: komponen native WireGuard per akun (wireproxy)

Tanggal: 2027-01-01. Persetujuan Kukuh: bangun VPN per akun + kembali ke chat,
termasuk memproses repo lokal ini (git/build) — 12.45 WIB.

## 0. Inventaris & preregistrasi (sebelum merge)
- Gap satu kalimat: MuseRoom Android belum bisa menjalankan tunnel WireGuard
  di dalam proses satu akun (VPN sistem Android hanya satu per profil),
  sehingga akun tidak bisa memakai konfigurasi VPN-nya sendiri bersamaan
  dengan akun lain yang memakai proxy Webshare.
- Yang sudah ada: proxy HTTP per proses (Forwarder + ProxyController),
  tanpa-proxy ikut VPN HP, Crypto Keystore AES-GCM. Tidak ada komponen
  WireGuard apa pun.
- Kriteria penerimaan (ditulis sebelum tes):
  1. CI membangun wireproxy dari sumber terpin untuk arm64-v8a + x86_64 dan
     smoke linux/amd64 jalan (configtest/help keluar 0).
  2. APK hasil CI terpasang di atas APK lama tanpa kehilangan akun/sesi.
  3. Impor .conf Proton JP-FREE#22 Kukuh di HP: akun terpilih jalur VPN,
     IP keluar terbaca Jepang di kepala chat, chat Muse termuat.
  4. Regresi nol: jalur proxy Webshare dan tanpa-proxy tetap seperti
     sebelumnya; kembali-ke-chat 5 skenario RENCANA-KEMBALI-KE-CHAT.md.
  5. Kunci privat tidak pernah tampil/dilog/dikirim; tersimpan terenkripsi
     Keystore, berkas runtime 0600 di cache proses dan dihapus saat berhenti.
- Perbandingan: ini penambahan kemampuan murni (jalur lama tetap ada,
  VPN opt-in per akun, default mati). Pasangan statistik ≥8 tidak berlaku
  untuk kemampuan biner baru;penilaian = incremental keep bila regresi nol,
  sesuai pengecualian pure-addition Bailian. Bukti handshake/IP hanya bisa
  E3 di HP Kukuh (berkas .conf miliknya tidak boleh dikirim ke mana pun),
  jadi keep final menunggu tes HP; CI memberi E2 (build + smoke).
- Failure modes dicek: FM-02 (dua jalur pickRoute beranda vs dalam chat —
  keduanya harus menawarkan VPN), FM-06 (unduh sumber di CI terpin commit,
  bukan tarball lepas), FM-07 (exec binary dari nativeLibraryDir +
  extractNativeLibs, ABI arm64 HP Kukuh), FM-08 (format config dicek dari
  README upstream, bukan ingatan), FM-15 (parser .conf menolak berkas
  rusak/kosong tanpa crash).
- Risiko: tinggi (komponen native + rahasia). Mitigasi: sumber terpin,
  opt-in, rollback = pasang APK sebelumnya / revert commit, data akun dan
  sesi tidak disentuh skema baru (field JSON tambahan saja).

## 1. Kandidat
- wireproxy (windtf/wireproxy, ISC, ~5,9k bintang, rilis 1.1.3):
  userspace WireGuard -> proxy HTTP/SOCKS5 lokal, tanpa root/TUN.
  ADOPT sebagai binary terpin commit, dibungkus lapisan tipis Kotlin.
- wireguard-android tunnel (GoBackend): butuh VpnService/TUN sistem,
  satu per profil — REJECT untuk per-akun bersamaan.
- sing-box: GPL, jauh lebih besar dari kebutuhan — REJECT.
- boringtun + netstack sendiri: membangun TCP stack sendiri, risiko dan
  waktu besar — REJECT, mekanisme wireproxy sudah membuktikan pola ini.
- OpenVPN userspace: tidak ada pola setara yang matang — REJECT.

## 2. Audit
- Lisensi ISC, sumber terbuka, dibangun dari sumber di CI (bukan binary
  unduhan), commit terpin di workflow. Tidak ada akun/telemetri; tunnel
  hanya ke endpoint di .conf pilihan Kukuh. Proxy lokal hanya bind
  127.0.0.1. Konfigurasi runtime berisi kunci privat: ditulis 0600,
  dihapus saat tunnel berhenti, log disaring dari baris kunci.

## 3-4. Staging & bungkus
- Staging = langkah CI terpisah sebelum assembleDebug: clone terpin,
  build linux/amd64 smoke, cross-build android arm64/x86_64 ke jniLibs
  sebagai libwireproxy.so. Gagal di langkah ini = build gagal, APK lama
  tetap yang terpasang di HP.
- Lapisan Kotlin tipis: VpnTunnel.kt (impor/validasi .conf, jalankan/
  hentikan proses, tunggu port lokal), Forwarder lama dipakai ulang
  sebagai penghitung byte di depan proxy HTTP wireproxy. Jalur proxy dan
  tanpa-proxy tidak diubah perilakunya.

## 5-6. Penerimaan & rollback
- CI hijau + artifact = E2. E3 = tes HP Kukuh (impor JP-FREE#22, IP
  Jepang, 5 skenario kembali-ke-chat). Belum E3 = belum dinyatakan beres.
- Rollback terlatih secara prosedur: APK sebelumnya (a4d5af2, run #10)
  masih ada; pasang di atasnya mengembalikan perilaku lama, data akun/
  sesi tetap (skema JSON hanya menambah field). Revert commit di repo
  mengembalikan sumber. Backup lokal sebelum edit: /tmp snapshot sesi ini.

## 7-8. Catat & amati
- Ledger: entri ini + README diperbarui pada commit yang sama.
- Jendela observasi: pemakaian nyata Kukuh sesudah pasang; gagal IP/
  handshake atau regresi jalur lama = rollback, bukan tambal diam-diam.
