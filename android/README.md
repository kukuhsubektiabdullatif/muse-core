# MuseRoom Android — tahap 1 uji bukti

Aplikasi Android pendamping MuseRoom, sederhana tapi modern
(graphite-brass Satu Fokus), fitur sama desktop:

- Tambah API key Webshare, 10 proxy otomatis muncul dan bisa dipilih.
  Tambah lagi, kelompok baru lagi.
- Tiap kelompok meteran sendiri: angka resmi langsung dari Webshare
  (termasuk pemakaian di luar MuseRoom), plus pemakaian lokal per Muse.
- Satu akun satu proses Android (`:slot1` sampai `:slot8`), jadi tiap akun
  proxy-nya sendiri bersamaan dan sesi loginnya terpisah.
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
