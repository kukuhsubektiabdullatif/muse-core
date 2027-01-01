# MuseRoom Android

![Logo MuseRoom](assets/logo-museroom.svg)

Logo final pilihan Kukuh: tulisan Muse Room putih dan pintu putih di latar
hitam (`assets/logo-museroom.png`, salinan teks base64 di
`assets/logo-museroom.png.b64`). Ikon aplikasi pintunya saja, diambil persis
dari logo final (`assets/museroom-door-icon-exact.png`, base64 di
`assets/museroom-door-icon-exact.png.b64`), bukan gambar ulang. Adaptive
icon latar hitam dengan foreground pintu persis itu; file PNG ikon dibuat
ulang dari base64 saat build karena konektor GitHub hanya bisa push teks.

Aplikasi Android pendamping MuseRoom, sederhana tapi modern
(graphite-brass Satu Fokus), fitur sama desktop:

- Tambah API key Webshare, 10 proxy otomatis muncul dan bisa dipilih.
  Tambah lagi, kelompok baru lagi.
- Tiap kelompok meteran sendiri: angka resmi langsung dari Webshare
  (termasuk pemakaian di luar MuseRoom), plus pemakaian lokal per Muse.
- Satu akun satu proses Android (`:slot1` sampai `:slot8`), jadi tiap akun
  proxy-nya sendiri bersamaan dan sesi loginnya terpisah.
- Akun bisa dipilih **Tanpa proxy (ikut jaringan/VPN HP)** saat tambah
  akun atau ganti proxy, untuk akun yang hidup di VPN HP. Membuka akun
  itu membersihkan proxy override prosesnya; pemakaian lokal jalur ini
  tidak dihitung. MuseRoom tidak menyediakan VPN sendiri.
- Tanpa batas angka akun bangun. Tidur/bangun kondisional mengikuti
  tekanan memori HP (`onTrimMemory` kritis + Low Memory Killer Android);
  membuka akun tidur membangunkannya tanpa login ulang.
- API key dan password proxy terenkripsi Android Keystore. Izin hanya
  internet dan notifikasi. Tidak ada token di log.

## Uji bukti di HP

1. Pasang APK, tambah kelompok pakai API key Webshare, pastikan 10 proxy
   muncul dan sisa resmi terbaca.
2. Tambah dua akun cadangan, kunci masing-masing ke proxy berbeda.
3. Buka akun pertama, catat IP keluar di kepala chat, login akun cadangan.
4. Buka akun kedua, IP keluar harus berbeda sesuai proxy-nya, dan login
   akun pertama tidak boleh muncul di akun kedua.
5. Buka lagi akun pertama: tetap login, IP tetap proxy-nya.

## Build

GitHub Actions workflow `build-android.yml` menghasilkan artifact
`museroom-android-apk` berisi APK debug sideload. Rilis resmi nanti
ditandatangani keystore Kukuh lewat GitHub Secrets, keystore tidak pernah
masuk repo.

## UI/UX dan sesi

Keputusan riset pola account manager premium, perbaikan sesi persisten
(URL chat terakhir dipulihkan, domain auth Meta tetap di dalam WebView),
dan penjelasan jujur batasan region ada di `RENCANA-UI-UX.md`. Ringkasnya:
beranda kartu akun ringkas dengan avatar inisial dan status Bangun/Tidur,
satu aksi utama Buka chat, aksi sekunder di menu, kelompok kuota ringkas
dengan detail proxy satu ketukan di dalam, pencarian bila isi banyak, dan
keadaan kosong yang mengajar langkah pertama. Proxy US tidak mengubah
region akun yang sudah terkunci; MuseRoom tidak melakukan spoofing region.

## VPN per akun + kembali ke chat (2027-01-01)

- Impor berkas `.conf` WireGuard lewat tombol **+ VPN** di beranda
  (mis. Proton JP-FREE#22). Isi berkas tersimpan terenkripsi Keystore,
  tidak ditampilkan lagi. Pasang ke akun lewat **Ganti jalur
  (proxy/VPN)** di menu akun atau menu chat.
- Tunnel jalan userspace di proses slot akun itu (wireproxy terpin,
  lihat `BAILIAN-WIREPROXY.md`), bukan slot VPN sistem Android, jadi
  akun lain tetap bisa proxy/VPN berbeda bersamaan. Pilihan jalur per
  akun: Proxy Webshare / VPN / Tanpa proxy (ikut jaringan/VPN HP).
- Tekan Home lalu ketuk ikon MuseRoom: kembali ke chat akun terakhir
  seperti ditinggal (task terpisah per slot + ruangan terakhir diingat).
  Tombol kembali in-app ke dashboard dihormati: sesudah itu ikon
  membuka dashboard. Recents menampilkan kartu per akun berlabel nama.

Logo lockup asli + panduan 5 tab bergambar (2027-01-01).
