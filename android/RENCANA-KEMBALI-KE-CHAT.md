# Rencana perbaikan: kembali ke chat seperti ditinggal

Status: rencana saja, belum deploy/push/build.

## Gejala
Tekan Home / kembali ke layar Android, lalu buka MuseRoom lagi: yang tampil dashboard, bukan chat akun yang sedang dibuka. Keinginan Kukuh: kembali persis seperti saat ditinggal, Muse tidak otomatis keluar.

## Penyebab paling mungkin (dari kode saat ini)

1. **Semua activity satu taskAffinity yang sama.**
   `AndroidManifest.xml`: `MainActivity` dan `Slot1..8Activity` semuanya `launchMode="singleTask"`, tanpa `android:taskAffinity` berbeda, jadi semuanya memakai affinity bawaan paket yang sama. Membuka akun memakai `FLAG_ACTIVITY_NEW_TASK or FLAG_ACTIVITY_REORDER_TO_FRONT` (`MainActivity.openAccount`, `AccountActivity.switchAccount`), tetapi karena affinity sama, Android menaruhnya di task yang sama: tumpukan [Dashboard, Chat akun].
2. **Ikon launcher menunjuk MainActivity yang singleTask.**
   Mengetuk ikon MuseRoom sesudah Home mengirim intent MAIN/LAUNCHER ke `MainActivity`. Aturan `singleTask`: bila instance sudah ada di task, intent dikirim ke instance itu dan **activity di atasnya di task yang sama dibuang**. Chat akun di atas dashboard ikut dibuang, yang tampil dashboard. Ini cocok persis dengan gejala, dan terjadi walau proses chat masih hidup.
3. **Recents hanya menampilkan satu task MuseRoom**, jadi tidak ada kartu terpisah untuk chat akun yang bisa dipilih kembali.
4. **Penyebab pendukung, bukan utama:** `AccountActivity.onTrimMemory` memanggil `sleepNow()` (finish + killProcess) pada tekanan memori kritis saat tidak foreground. Sesudah Home, `foreground=false`, jadi di HP dengan memori ketat/MIUI proses slot bisa dimatikan. Itu sendiri tidak harus mengembalikan ke dashboard (catatan task Android biasanya memulihkan activity teratas), tetapi bergabung dengan poin 2 hasilnya dashboard dan chat harus dimuat ulang. Sesi/URL terakhir sudah tersimpan (`persistAll` di onPause), jadi pemulihan tanpa login ulang sudah disiapkan.

Yang bukan penyebab: tidak ada `excludeFromRecents`, tidak ada `finish()` di onPause/onStop, tombol kembali in-app (`goHome`) hanya dari tombol kembali/kepala chat.

## Rencana perbaikan

### Tahap 1 — pisahkan task per ruangan (akar masalah)
- Beri `android:taskAffinity` berbeda: MainActivity `id.museroom.app.main`, tiap slot `id.museroom.app.slotN`. Tetap `launchMode="singleTask"` per slot supaya satu akun satu ruangan tidak dobel.
- Tambahkan `android:autoRemoveFromRecents="false"` eksplisit dan label task per akun bila memungkinkan (`taskDescription` nama akun) supaya Recents menampilkan kartu dashboard dan kartu tiap akun yang bangun secara terpisah.
- Uji perilaku ikon launcher di HP Kukuh (MIUI): sesudah Home dari chat, ketuk ikon MuseRoom harus membawa task terakhir (chat), bukan dashboard. Bila MIUI tetap membuka MainActivity, lanjut tahap 2.

### Tahap 2 — ingat ruangan terakhir (jaminan perilaku)
- Simpan `lastForegroundAccountId` + waktu saat chat akun resume; hapus/tandai "dashboard dipilih" hanya bila Kukuh sendiri menekan tombol kembali ke dashboard di dalam aplikasi.
- `MainActivity` menerima intent launcher: bila ada ruangan terakhir dan dashboard tidak dipilih manual, langsung teruskan ke slot akun itu (`REORDER_TO_FRONT`) tanpa menampilkan dashboard berkedip. Bila tidak ada, tampil dashboard seperti biasa.
- Ini juga menutup kasus proses slot dimatikan sistem: membuka ikon memulihkan akun terakhir, URL terakhir dan sesi dari penyimpanan yang sudah ada, tanpa login ulang.

### Tahap 3 — tidur tidak mengusir pengguna
- `onTrimMemory`: jangan `sleepNow()` untuk akun yang terakhir dilihat pengguna kecuali tekanan benar-benar kritis berulang; cukup `webView.onPause()` + simpan keadaan. Tidur penuh tetap untuk akun latar lain dan tombol Tidurkan manual.
- Pastikan `onPause` tidak menghancurkan WebView; yang sudah ada hanya pause + persist, pertahankan.

### Verifikasi di HP Kukuh (sesudah disetujui dan dibangun)
1. Buka chat akun, tekan Home, ketuk ikon MuseRoom: kembali ke chat yang sama, posisi/URL sama.
2. Buka chat, pindah aplikasi lain, kembali lewat Recents: kartu chat akun tampil dan kembali ke chat.
3. Dari chat tekan tombol kembali in-app ke dashboard, Home, buka ikon: tetap dashboard (pilihan manual dihormati).
4. Ganti akun sebelah, Home, kembali: akun terakhir yang tampil.
5. Diamkan lama / buka banyak aplikasi, kembali: sesi tetap, tidak login ulang, maksimal muat ulang URL terakhir.

## Risiko
- Task terpisah membuat Recents menampilkan beberapa kartu MuseRoom; itu perilaku aplikasi multi-ruangan yang wajar, tetapi perlu dilihat Kukuh apakah mengganggu. Mitigasi: label nama akun jelas di tiap kartu.
- Perilaku ikon launcher berbeda antar launcher/MIUI; tahap 2 adalah jaminan bila tahap 1 saja tidak cukup di HP Kukuh.
- Mengubah taskAffinity tidak menyentuh data sesi/proxy/kuota; akun dan kelompok lama aman. Risiko utama hanya navigasi, diuji dengan 5 skenario di atas sebelum dinyatakan beres.
- Memori: menahan akun terakhir tidak menambah batas bangun; tidur kondisional untuk akun latar tetap jalan.
