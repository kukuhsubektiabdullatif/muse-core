# Rencana UI MuseRoom Android — kepala chat sempit & dashboard rapi

Status: DISETUJUI Kukuh 1 Jan 2027 dan dikerjakan, ditambah menu Pasang MCP,
klik link, dan pengalih akun (panah + avatar) tetap satu baris 40dp di kepala chat.

## Masalah dari screenshot 1 Jan 2027 11.13–11.20 WIB

1. Kepala layar chat terlalu luas: nama akun, sisa kuota, reset, dan IP
   keluar bertumpuk 5 baris di kolom sempit, tombol kembali/muat ulang/menu
   besar-besar. Mengganggu isi chat.
2. Dashboard masih kartu besar bertumpuk per akun (avatar, status, IP,
   pemakaian, tombol Buka chat besar).
3. Istilah "Kelompok Webshare" dan "Kelompok kuota" tidak dipahami orang awam.

## 1. Kepala chat sempit setinggi notif bar

Satu baris saja, tinggi total sekitar 36–40dp (sekelas status bar HP),
tidak lebih. Isi dari kiri ke kanan:

- Tombol kembali kecil (‹), target sentuh tetap nyaman tapi visual kecil,
  tanpa kotak latar besar.
- Avatar Muse kecil (24–28dp, lingkaran).
- Nama akun satu baris, terpotong rapi (ellipsis) bila panjang.
- Di bawah nama ATAU di sampingnya, teks kecil 11sp satu baris:
  "sisa 938,9 MB · IP 45.38.107.97" — juga ellipsis, tidak pernah
  membungkus ke baris kedua.
- Tombol muat ulang kecil (↻) dan menu titik tiga kecil (⋮, isinya
  Ganti proxy) di kanan, tanpa latar kotak besar.

Aturan keras:
- Semua teks kepala chat maxLines=1 + ellipsize, tidak ada wrap.
- Tinggi header dikunci (layout height tetap), jadi tidak bisa membengkak
  walau nama akun panjang atau IP belum terbaca.
- Info lengkap (reset tanggal, pemakaian lokal, status proxy) tidak tampil
  di kepala chat; tempatnya di Monitoring/detail. Kepala chat hanya
  identitas + sisa kuota + IP ringkas.
- Indikator loading tetap garis tipis 2–3dp di bawah header, hanya saat
  memuat.

## 2. Dashboard dipercantik, sederhana modern premium

- Kepala dashboard ringkas: judul MuseRoom + tombol info kecil.
  Subjudul satu baris pendek atau dihilangkan bila sempit.
- Dua tombol tambah sejajar, ukuran sedang, tidak mendominasi:
  "+ Tambah akun" (aksen) dan "+ Proxy" (netral).
- Jarak antar bagian konsisten, kartu permukaan dengan sudut membulat
  dan garis tepi sangat tipis, bukan blok besar polos.
- Tipografi: judul bagian kecil huruf kapital renggang (mis. AKUN,
  MONITORING) gaya aplikasi premium, isi tetap mudah dibaca awam.

## 3. Istilah awam: Proxy dan Monitoring

- Tombol "+ Kelompok Webshare" → "+ Proxy".
  Di dalamnya tetap terintegrasi Webshare: ketuk → tempel API key →
  10 proxy + meteran resmi muncul otomatis. Penjelasan di dalam dialog
  boleh menyebut Webshare sekali ("Tempel API key Webshare"), karena di
  situ pengguna memang mengambil kuncinya dari Webshare.
- Judul "Kelompok kuota" → "Monitoring".
- Semua teks tampil ke pengguna yang berbunyi "kelompok" diganti:
  - "Nama kelompok" → "Nama proxy" (atau "Beri nama, mis. pejuang cuan")
  - "Hapus kelompok" → "Hapus proxy"
  - "Menu kelompok …" → "Menu proxy …"
  - "Belum ada kelompok…" → "Belum ada proxy. Ketuk + Proxy di atas…"
  - "proxy tanpa kelompok" → "proxy manual" / dihilangkan
  - "Gagal tambah kelompok" → "Gagal tambah proxy"
  - Langkah mulai: "1. Tambah proxy, 10 proxy muncul otomatis."
- Nama internal kode (QuotaGroup, groupId) tidak diubah; hanya teks UI.
  Risiko nol ke data tersimpan.

## 4. Daftar akun satu baris rapi, avatar Muse

Per akun satu baris (list row), bukan kartu besar:

[avatar] Nama akun            ● Bangun · sisa 938,9 MB   [⋮]
         proxy006 · IP terakhir 45.38.107.97 (teks kecil, 1 baris)

- Avatar: ikon/avatar Muse sendiri. Urutan pilihan:
  a. Avatar akun Muse asli bila bisa diambil dari sesi WebView
     (perlu uji: halaman muse.ai memuat foto profil; mengambilnya
     berarti membaca DOM/cookie sesi — dinilai dulu risikonya, jangan
     sampai menyentuh token).
  b. Bila tidak aman/tidak bisa: avatar Muse bawaan aplikasi (aset
     yang sudah ada di proyek) dalam lingkaran, dibedakan warna ring
     per akun supaya tetap mudah dikenali sekilas.
  c. Inisial hanya cadangan terakhir.
- Ketuk baris = buka chat. Tidak ada tombol "Buka chat" besar.
- Menu ⋮ kecil: Ganti proxy, Ganti nama, Tidurkan (bila bangun),
  Hapus akun.
- Status ditulis kata (Bangun/Tidur) + titik warna, sisa kuota ringkas
  di baris yang sama, detail IP/pemakaian lokal teks kecil satu baris
  ellipsis.
- Baris dipisah garis tipis, tinggi baris seragam ±64dp.

Monitoring di bawahnya tetap kartu ringkas per proxy:
nama, sisa besar berwarna (hijau/kuning/merah), bar tipis,
"terpakai X (Y%) · reset tanggal · 10 proxy · 9 bebas",
ketuk untuk detail daftar proxy. Menu ⋮: detail, refresh, ganti nama,
hapus proxy.

## Urutan pengerjaan (setelah Kukuh setuju)

1. Kepala chat sempit (AccountActivity + helper tombol kecil di Ui.kt).
   Paling mengganggu, dikerjakan dan dibuktikan duluan.
2. Ganti istilah Proxy/Monitoring di semua teks UI (MainActivity,
   AccountActivity, dialog). Mekanis, risiko rendah.
3. Daftar akun satu baris + avatar (MainActivity, Ui.kt).
4. Percantik dashboard: judul bagian, jarak, tombol tambah, kartu
   Monitoring.
5. Kompilasi Kotlin lokal, push, build Actions, unduh APK, kirim ke
   Kukuh, verifikasi dari screenshot HP: kepala chat satu baris,
   dashboard satu baris per akun, istilah baru.

## Risiko

- Avatar akun asli dari WebView: belum terbukti bisa diambil tanpa
  menyentuh sesi; bila ragu, pakai avatar Muse bawaan + ring warna.
  Jangan pernah membaca/menyimpan token sesi untuk ini.
- Header dikunci tinggi: nama akun sangat panjang akan terpotong;
  diterima, nama penuh tetap terlihat di dashboard dan menu.
- Tombol kecil: target sentuh dijaga minimal ±40dp area ketuk walau
  ikon visual kecil, supaya tidak sulit diketuk.
- Ganti istilah hanya teks UI; data lama (nama proxy, akun, sesi)
  tidak berubah, pasang menimpa aman.
- Tidak ada perubahan jalur proxy, sesi, atau kuota dalam rencana ini;
  murni tata letak dan kata.
