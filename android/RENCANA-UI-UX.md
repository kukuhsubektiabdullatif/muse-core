# MuseRoom Android — riset referensi dan keputusan UI/UX

Tanggal: 1 Januari 2027. Konteks: dua akun terbukti login terpisah dengan
IP keluar sesuai proxy masing-masing, tetapi keluar-masuk akun kembali ke
dashboard awal dan beranda terasa seperti panel teknis.

## Pola referensi yang dipakai

Dari pola account switcher / workspace manager premium (Slack, Notion,
Linear, Google account switcher, Material account menu):

1. **Akun saat ini harus jelas sebelum ketukan apa pun.** Avatar inisial,
   nama besar, dan status ditulis dengan kata (Bangun/Tidur), bukan hanya
   warna titik.
2. **Satu aksi utama per kartu.** Buka chat adalah satu-satunya tombol
   aksen; seluruh kartu juga bisa diketuk. Aksi sekunder (ganti proxy,
   ganti nama, tidurkan, hapus) masuk menu ⋮ supaya beranda tidak penuh
   tombol dan orang awam tidak salah pencet aksi berbahaya.
3. **Tambah akun terpisah dari beralih akun.** Tombol + Tambah akun dan
   + Kelompok Webshare selalu terlihat di atas, tidak bercampur daftar.
4. **Kembali ke tempat terakhir.** Tiap akun membuka halaman/chat terakhir
   yang ditinggalkan, bukan dashboard awal. Ini perilaku standar tab dan
   workspace premium.
5. **Detail teknis satu lapis di dalam.** IP proxy mentah, daftar 10 proxy,
   dan status WebView tidak memenuhi beranda. Beranda menampilkan yang
   dipakai mengambil keputusan: sisa kuota kelompok, IP keluar terakhir,
   pemakaian lokal. Daftar proxy ada di detail kelompok, info teknis di
   dialog Tentang.
6. **Keadaan kosong mengajar.** Pengguna baru diberi langkah 1-2-3-4,
   bukan kalimat kosong.
7. **Pencarian hanya bila perlu.** Muncul bila akun+kelompok lebih dari 4,
   supaya layar awal tetap sederhana.
8. **Error bisa ditindaklanjuti.** Halaman gagal termuat menampilkan sebab
   dan tombol Coba lagi / Kembali untuk ganti proxy, bukan layar putih.
9. **Target sentuh besar, teks status eksplisit.** Tombol ikon minimal
   48dp dengan deskripsi aksesibilitas.

Yang sengaja tidak ditampilkan di beranda: IP:port semua proxy, panel uji
bukti tahap 1, slot proses, dan angka teknis WebView. Semuanya tetap ada
di detail/dialog bila dibutuhkan.

## Perbaikan sesi (akar keluhan)

- URL chat terakhir per akun disimpan (`state-<akun>.json`) dan dipulihkan
  sesudah proxy terpasang; membuka akun yang sama lagi hanya membawa
  jendelanya ke depan, tidak memuat ulang dari awal.
- Domain auth Meta/Muse tetap di dalam WebView akun: `auth.meta.com` dan
  seluruh `*.meta.com`, `*.muse.ai`, `*.meta.ai`, plus penyedia login
  Google/Facebook/Instagram/Apple/Microsoft. Sebelumnya `auth.meta.com`
  dilempar ke browser HP dan error. Pencocokan domain diperketat memakai
  batas titik supaya domain mirip tidak ikut dipercaya.
- `setDataDirectorySuffix` per slot dipasang sebelum kelas
  `android.webkit` apa pun disentuh di proses itu; cookie dan cookie pihak
  ketiga diterima sebelum halaman dimuat; `CookieManager.flush()` sesudah
  halaman selesai, saat pause, dan sebelum tidur/hapus.
- DOM storage dan database WebView aktif, cache mode default.
- Slot bekas akun lain dibersihkan sesinya sebelum dipakai akun baru,
  termasuk bila akun lama dihapus saat prosesnya tidur, supaya login tidak
  diwarisi akun berikutnya.
- Hapus akun membersihkan sesi slot itu; Tidurkan menghentikan proses akun
  tanpa menghapus sesi.

## Batasan region padahal proxy US

Proxy US mengubah IP keluar, bukan region akun. Fitur yang terkunci region
tetap bisa ditolak karena:

1. Region akun biasanya ditetapkan saat pendaftaran dan melekat pada akun,
   bukan dihitung ulang dari IP setiap permintaan.
2. IP proxy datacenter mudah dikenali sebagai datacenter/VPN dan basis data
   geolokasinya bisa menunjuk lokasi lain atau ditandai tidak tepercaya,
   jadi "IP US" di layar belum tentu dibaca layanan sebagai pengguna US.
3. Sinyal perangkat lain tetap Indonesia: zona waktu, bahasa/locale,
   nomor telepon dan metode pembayaran akun, riwayat login sebelumnya.
4. Kebijakan fitur bisa per akun/per negara asal akun, bukan per IP.

MuseRoom tidak membuat fitur spoofing region, timezone, atau locale untuk
mengakali batasan itu. Yang ditampilkan aplikasi hanya IP keluar apa
adanya supaya pengguna tahu jalur akunnya.
