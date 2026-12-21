# Catatan Fitur & Rencana Pengembangan Musecore

Dokumen ini merangkum fitur yang sedang direncanakan/dikembangkan di Musecore
beserta catatan desainnya. Terinspirasi oleh aplikasi pengelola akun Muse lain
di komunitas (terima kasih untuk inspirasinya), lalu disesuaikan dengan
kebutuhan dan arsitektur Musecore.

## Fitur yang direncanakan / dikembangkan

1. **VPS / SSH Tunnel** — profil VPS (nama, mode Tunnel SSH / Proxy SOCKS5 /
   Proxy HTTP, host, port, user, autentikasi Password / Private Key / SSH Agent,
   port SOCKS lokal 0 = otomatis). Satu profil aktif dipakai semua akun:
   tunnel `ssh.exe -D 127.0.0.1:<port>` atau proxy langsung → satu port SOCKS
   lokal. Ada: konfirmasi fingerprint SSH (Masuk/Percaya/Batal), `known_hosts`,
   `SSH_ASKPASS` untuk password, timeout + auto-reconnect, "Wajib lewat VPS"
   (blokir Muse saat tunnel belum tersambung), "Sambungkan otomatis & tetap
   aktif di latar belakang" (tutup jendela → tetap hidup di tray, reaksi
   sleep/resume PC), "Tes IP keluar" (ipwho.is), "Putuskan tunnel & bersihkan
   proxy", "Hapus password VPS tersimpan", hapus profil, indikator jalur
   `Perangkat ini → VPS → Muse`.
2. **Impor Webshare** — modal API key Webshare + kode negara (opsional) →
   otomatis jadi profil SOCKS5; API key hanya dipakai sekali.
3. **Slot akun (fitur Akun)** — warna avatar (8 pilihan: Arang, Biru Muse,
   Hutan, Plum, Burgundi, Hijau Laut, Tanah, Baja) + foto kustom JPEG ≤ 256 KB
   (ganti/hapus); status manual Aktif / Daftar tunggu / Belum login + tombol
   Tandai login / Tandai belum login; satu akun "Dipantau" (focal); pencarian
   akun (Ctrl/Cmd+F), filter status, toggle tampilan Grid / Daftar padat,
   paginasi 48/halaman, layar detail slot (status sesi, terakhir dibuka, jalur
   VPS, edit nama/warna/foto, hapus slot diblokir saat jendela akun terbuka),
   tombol Daftar (`muse.ai/join`), info "Terakhir dibuka".
4. **Layar Monitor sesi** — tab khusus: urutan aktivitas akun dipantau & waktu
   terakhir dibuka, filter Semua / Dipantau / Login terdeteksi, pencarian,
   kartu akun dengan aksi Buka / Pantau / Detail, paginasi.
5. **Lain-lain** — Periksa pembaruan in-app dari GitHub Releases + banner
   update (Download / Nanti / Lewati versi) + Versi aplikasi; shortcut
   Ctrl/Cmd+1–4 untuk pindah tab dashboard, Ctrl/Cmd+F cari.

Catatan pembanding: Musecore sudah punya tab bar + split view, panel Proxy
pool penuh (probe/cancel, tag_salah/mati, lock/hold per akun, Export/Import
JSON, relay SOCKS5 ber-kredensial per akun), Change IP per akun + rollback,
deteksi profil/avatar/nama Muse otomatis, toast + unread, sleep/wake per akun,
ganti bahasa ID/EN, sembunyikan sidebar.

---

# Catatan Desain — VPS / SSH Tunnel

Prinsip: jangan merusak jalur proxy pool per akun yang sudah jalan. VPS adalah
**jalur global opsional** di atasnya; kalau tidak aktif, perilaku Musecore
tetap seperti sekarang.

## Keputusan desain awal

- **Penyimpanan**: file `vps.json` di `%APPDATA%\id.noobicore.musecore`
  (tulis atomik seperti `accounts.json`/`pool.json`), berisi `profiles`,
  `selected`, `required`, `autoConnect`. Password SSH/proxy disimpan sebagai
  `enc:<base64>` memakai DPAPI yang sudah ada di `proxies.rs` (ekstrak ke
  helper bersama, mis. `secrets.rs`: `seal`/`unseal`/`dpapi_protect`/
  `dpapi_unprotect`; `proxies.rs` memakainya juga). Key privat SSH disimpan
  sebagai path file (tidak disalin), file dicek ada saat menghubungkan.
- **Mode koneksi**: `ssh` (default, port 22), `socks` (port 1080), `http`
  (port 8080).
- **Satu tunnel aktif** untuk semua akun. Saat tunnel aktif, semua view
  akun (tab & jendela) memakai `socks5://127.0.0.1:<port>`; saat tidak aktif,
  akun kembali ke proxy pool masing-masing / langsung.
- **Prioritas rute**: bila tunnel VPS aktif → rute VPS menang atas proxy pool
  per akun (semua akun berbagi satu IP keluar). Saat VPS
  diputus → akun kembali ke proxy pool / langsung. Perubahan rute memicu
  `reopen_on_new_route`/recreate view seperti ganti proxy.
- **SSH**: pakai `%SystemRoot%\System32\OpenSSH\ssh.exe` dengan argumen:
  `-F none -N -T -D 127.0.0.1:<port>` + `ExitOnForwardFailure=yes`,
  `ConnectTimeout=15`, `TCPKeepAlive=yes`, `ServerAliveInterval=20`,
  `ServerAliveCountMax=6`, `NumberOfPasswordPrompts=1`, `ForwardAgent=no`,
  `PreferredAuthentications=publickey,password,keyboard-interactive`,
  `IdentitiesOnly=yes`, `-i <key>` untuk auth key. Password lewat
  `SSH_ASKPASS` (`SSH_ASKPASS_REQUIRE=force`, `DISPLAY` diisi) yang menunjuk
  ke `musecore.exe --ssh-askpass` (mode khusus di `main`) dengan secret dari
  environment sementara; `known_hosts` disimpan di folder data app.
  Konfirmasi host key: prompt yes/no dari ssh ditangkap lewat askpass helper,
  UI menampilkan dialog "Autentikasi SSH — Cocokkan fingerprint dengan panel
  VPS" (Masuk / Percaya / Batal); setuju → `StrictHostKeyChecking=ask`
  diteruskan dengan jawaban `yes`, batal → tunnel dihentikan.
- **Mode socks/http**: pakai relay lokal yang sudah ada (`relay.rs`) dengan
  upstream dari profil VPS (SOCKS5/HTTP + kredensial) → port SOCKS lokal
  untuk semua view. Tidak perlu `ssh.exe`.
- **Port lokal**: `local == 0` → pilih port bebas (bind `127.0.0.1:0` lalu
  tutup untuk membaca nomor; atau loop 20000–40000). Port pilihan user dicek
  tidak dipakai.

## Tahap 1 — Model data + penyimpanan + secret

- `src-tauri/src/vps.rs`: struct `VpsProfile { id, name, mode, host, port,
  user, auth, keyPath, localPort, hasSecret }`, `VpsState { profiles,
  selected, required, autoConnect }`, `VpsStore::{load, save, list_view,
  add/update/delete/select/set_required/set_auto_connect/set_secret}`.
- Secret disimpan terpisah per profil (`secretEnc`) dan tidak pernah dikirim
  ke UI — hanya `hasSecret: bool` (seperti `berKredensial` di pool).
- Pindahkan helper DPAPI `seal`/`unseal`/`dpapi_*` dari `proxies.rs` ke
  `secrets.rs`; `proxies.rs` memakainya (tanpa ubah format `enc:`/`plain:`).
- Command: `vps_list`, `vps_save(profile, secret?)`, `vps_delete(id)`,
  `vps_select(id)`, `vps_set_required(enabled)`,
  `vps_set_auto_connect(enabled)`, `vps_clear_secret(id)`.
- Validasi: nama 1–60, host wajib (IP/hostname valid), port 1–65535, SSH user
  wajib untuk mode ssh, key file harus ada untuk auth key, `local` 0–65535
  (0 = otomatis), mode hanya ssh/socks/http.
- Tes Rust: simpan/muat, secret DPAPI bulat-balik + tidak bocor di list,
  migrasi/toleransi file rusak, validasi.

## Tahap 2 — Runner tunnel (`tunnel.rs`) + status

- `VpsTunnel` (state Tauri): status `{ state: 'off' | 'connecting' |
  'online' | 'error', profileId?, host?, port?, error? }`, proses `ssh`
  (`Child`) atau relay (untuk socks/http), port lokal aktif, generation
  counter untuk membatalkan start lama.
- `connect(app, profile)`:
  - mode ssh: cek `ssh.exe`, pilih port, spawn ssh dengan env askpass +
    secret, tunggu port lokal siap (TCP connect 127.0.0.1:port berhasil =
    online; timeout ~20 dtk → error dengan pesan jelas), pantau
    `child.wait()` → kalau mati tak sengaja → status error / coba reconnect.
  - mode socks/http: `relay::start(upstream, rx)` → port relay = port lokal,
    status online; stop = kirim shutdown.
- `disconnect(app)`: hentikan proses/relay, tutup port, status off, emit
  `vps:status-changed`.
- Auto-reconnect: saat proses ssh mati dan `autoConnect`/pernah online,
  coba ulang bertahap (2, 5, 10, 20 dtk, reset saat sukses).
- Reaksi PC resume (`WM_POWERBROADCAST`/tauri event PowerModeChanged tidak
  tersedia langsung → timer health check / retry loop tetap jalan; saat resume
  dan status error coba connect ulang).
- Command: `vps_connect`, `vps_disconnect`, `vps_status`, `vps_test_exit_ip`
  (GET `http://ipwho.is/` lewat tunnel → `{ ip, country }`), `vps_answer_hostkey`
  (terima/tolak fingerprint yang tertunda), `vps_event` emit
  `vps:status-changed`, `vps:hostkey-prompt`.
- Askpass helper: di `main()` sebelum builder, kalau `argv` berisi
  `--ssh-askpass` → baca prompt dari `SSH_ASKPASS_PROMPT`/argv; untuk prompt
  password cetak secret dari env `MUSECORE_SSH_SECRET`, untuk prompt
  yes/no cetak jawaban dari file keputusan (env `MUSECORE_SSH_ANSWER`) lalu
  keluar; tidak menjalankan GUI.

## Tahap 3 — Integrasi rute ke view akun + aturan "Wajib lewat VPS"

- `windows.rs::proxy_args` dan `tabs.rs::embedded_view`: rute akun =
  - jika tunnel VPS `online` → `--proxy-server=socks5://127.0.0.1:<vpsPort>
    --proxy-bypass-list=<-loopback>` (tanpa relay pool);
  - selain itu → perilaku sekarang (relay proxy pool per akun atau langsung).
- Perubahan status VPS (online/off) → `tabs::place/emit` + reopen view tab &
  jendela akun yang terbuka agar memakai rute baru (seperti
  `reopen_on_new_route`, tapi semua akun sekaligus; view tab di-recreate
  dengan argumen baru).
- `required == true` dan status bukan `online`:
  - `tabs::open` / `accounts_show` menolak membuka akun (Muse tidak dimuat);
  - `accounts_open` (jendela akun) ditolak;
  - UI menampilkan banner "Mode wajib VPS aktif. Profil terpilih: <nama>."
    dan tombol diarahkan ke layar VPS.
- Saat tunnel online lagi → view yang tertunda bisa dibuka normal.
- Monitor latar (hidden view) juga memakai argumen rute VPS saat online;
  saat tunnel berubah, hidden view di-recreate.
- Tes unit: penentuan rute (VPS online menang; off kembali ke pool), port
  parsing, aturan required.

## Tahap 4 — UI layar VPS + dialog fingerprint

- Tambah panel/tab VPS di UI (mengikuti gaya Musecore; layar "VPS" berisi):
  - daftar chip profil VPS (pilih, "+ Profil baru", "Webshare" — fitur #2
    menyusul), 
  - indikator jalur `Perangkat ini → <VPS/Langsung> → Muse` + status
    connecting/online/error + banner "Tunnel sedang aktif — Putuskan",
  - form: Nama profil, mode segment (Tunnel SSH / Proxy SOCKS5 / Proxy HTTP),
    host, port, user / username, autentikasi (Password SSH / Private Key /
    SSH Agent) + pilih file key, password (dengan tombol tampil/sembunyi,
    placeholder "Sudah tersimpan terenkripsi"), port SOCKS lokal (details),
    switch "Wajib lewat VPS", switch "Sambungkan otomatis & tetap aktif di
    latar belakang",
  - aksi: **Simpan & Hubungkan**, **Simpan**, **Tes IP keluar** (hasil IP +
    negara), **Putuskan**, **Hapus profil** (konfirmasi), di halaman Atur /
    pengaturan: **Putuskan tunnel & bersihkan proxy**, **Hapus password VPS
    tersimpan**.
  - dialog konfirmasi fingerprint SSH (fingerprint + Masuk / Percaya / Batal).
- `ui/bridge.ts`: API `vps*` + event `onVpsStatus`, `onVpsHostkeyPrompt`.
- i18n ID/EN untuk semua teks baru; stylesheet mengikuti tema gelap/terang.
- Status di toolbar/sidebar (chip kecil) agar user tahu VPS sedang aktif.

## Tahap 5 — Lifecycle, auto-connect, tray, dan tes akhir

- Auto-connect saat start (jika `autoConnect` dan ada profil terpilih) dan
  tetap aktif saat jendela ditutup ke tray; quit penuh lewat tray harus
  mematikan tunnel/relay (tidak meninggalkan `ssh.exe` yatim; matikan child
  process saat app exit).
- Health check berkala; reconnect otomatis; saat resume dari sleep dan PC
  bangun, cek port lokal lalu reconnect bila perlu.
- `vps_select` saat tunnel aktif: tolak/tampilkan pesan "Putuskan koneksi
  terlebih dahulu untuk mengubah profil atau mode wajib VPS".
- Semua pembukaan akun (tab, jendela, monitor) menghormati status VPS dan
  `required`.
- Tes end-to-end dengan VPS/SSH nyata (atau proxy SOCKS5 langsung):
  1) Simpan profil SSH password/key → Connect → status online → buka akun →
     cek IP keluar lewat tunnel (Tes IP keluar / halaman ipwho.is di view) =
     IP VPS; 2) Putuskan → akun kembali ke proxy pool/direct; 3) Wajib lewat
     VPS aktif + tunnel mati → akun tidak bisa dibuka; 4) autoConnect +
     tutup jendela → tunnel tetap hidup, buka lagi langsung online;
     5) hapus password tersimpan → `hasSecret=false`, connect gagal minta
     password; 6) restart app → profil & pengaturan bertahan, secret masih
     terbaca lewat DPAPI.
- `cargo test` + `tsc --noEmit` + `cargo build --release` bersih; tidak
  mengubah perilaku jalur tanpa VPS.

---

# Catatan Desain — Slot Akun

Status: **selesai** (commit terpisah setelah #2). Layar baru "Akun" di sidebar
(tombol terpisah, docking seperti Proxy pool/VPS) + field baru di `accounts.json`.

- **Model (`accounts.rs`)**: `avatarColor` (8 id: `arang`, `biru`, `hutan`,
  `plum`, `burgundi`, `hijau_laut`, `tanah`, `baja`; default `arang`),
  `avatarPhoto` (data URL `image/jpeg` ≤ 256 KB, validasi magic byte + ukuran
  di core; string kosong = hapus), `statusManual` (`aktif` / `daftar_tunggu` /
  `belum_login`; kosong = ikut login terdeteksi), `focal` (hanya satu akun,
  setting satu melepas yang lain), `lastOpenedAt` (diisi `mark_opened` saat
  `accounts_show` / `accounts_open`). Field lama di-backfill; file rusak
  (warna/status/foto invalid) disembuhkan saat load.
- **Avatar efektif**: `avatarPhoto` > `avatar` Muse > huruf awal di warna
  `avatarColor`. Dipakai di sidebar, tab strip, panel header, dan layar Akun.
  Tab/panel membawa `avatarColor` (tabs.rs).
- **Command**: `accounts_update` sudah menerima field baru (validasi ketat,
  errornya teks Indonesia), `accounts_open_ids` (akun dengan jendela Muse
  terbuka, untuk blokir hapus slot).
- **UI (`SlotPanel.tsx`)**: grid kartu (avatar besar, nama, status, jalur
  koneksi, terakhir dibuka, bintang Dipantau) atau daftar padat; cari nama/id
  (Ctrl/Cmd+F fokus otomatis), filter status, toggle Grid/Daftar, paginasi
  48/halaman, tombol **Daftar** (`muse.ai/join`). Klik kartu → layar detail
  slot: edit nama, 8 swatch warna + ‹ ›, foto kustom (pilih/ganti/hapus; foto
  di-resize ke JPEG ≤ 256 KB di renderer sebelum dikirim), status manual +
  Tandai login / Tandai belum login, info status sesi / terakhir dibuka /
  jalur VPS global / koneksi pool, tombol Buka / Buka di jendela / Pantau /
  Hapus slot (disabled saat akun punya jendela atau tab terbuka).
- **Sidebar**: tombol "Akun" (ikon grid) di atas Proxy pool; kartu akun
  menampilkan foto/warna baru + bintang kecil untuk akun dipantau; baris
  status menampilkan "Daftar tunggu" bila diset manual.
- ☑ `cargo test` (80 lulus) · `npm run build` · smoke test CDP (filter, cari,
  grid/daftar, warna, foto JPEG asli, status manual, focal, rename, blokir
  hapus saat tab terbuka, terakhir dibuka).

---

# Catatan Desain — Monitor Sesi

Status: **selesai**. Layar baru "Monitor sesi" di sidebar (tombol terpisah,
docking seperti Proxy pool/VPS/Akun).

- **Data aktivitas**: field baru `lastActivityAt` di `accounts.json`; diisi
  saat akun dibuka (`mark_opened`), saat balasan baru masuk (`handle_message`
  di `notifications.rs`, lewat `notify_list_changed`), dan saat status login
  berubah (`profile.rs` → `note_activity`).
- **Monitor latar**: `Monitor::active_ids()` + command `accounts_monitored`
  mengembalikan akun yang tab monitor tersembunyinya sedang jalan (dipakai
  layar untuk indikator titik hijau).
- **UI (`SessionMonitorPanel.tsx`)**: tabel "urutan aktivitas" — akun diurut
  dari `lastActivityAt`/`lastOpenedAt` terbaru; kolom Akun (avatar, nama,
  bintang Dipantau, status manual), Status sesi (Terhubung / Belum terhubung /
  Tidur + titik monitor latar), Aktivitas terakhir, Terakhir dibuka, dan aksi
  **Buka (▶)** / **Pantau (★)** / **Detail**. Filter **Semua / Dipantau /
  Login terdeteksi**, pencarian (Ctrl/Cmd+F auto-fokus), paginasi 48/halaman.
- **Navigasi**: tombol "Detail" membuka layar Akun langsung pada detail slot
  akun itu; tombol "Buka" menutup monitor dan membuka tab akun.
- ☑ `cargo test` (80 lulus) · `npm run build` · smoke test CDP (sidebar, tabel
  urutan aktivitas, filter, cari, Ctrl+F, toggle dipantau, lompat ke detail
  slot, buka tab, `accounts_monitored`/`accounts_open_ids`, urutan naik setelah
  dibuka, screenshot).

- **Integrasi ke kartu akun (permintaan user)**: layar terpisah Monitor sesi
  dihapus (`SessionMonitorPanel.tsx` + tombol sidebar dihapus). Semua datanya
  masuk ke kartu akun di panel Accounts (kartu diperbesar): selain avatar/nama/
  status/aksi, tiap kartu menampilkan baris **Status sesi** (Terhubung / Belum
  terhubung / Tidur), **Aktivitas terakhir**, **Terakhir dibuka**, **Koneksi**
  (langsung / lewat proxy pool), indikator **● Dipantau latar** bila tab
  monitor tersembunyi sedang berjalan (poll `accounts_monitored`), plus tooltip
  status. Toolbar panel Accounts mendapat filter **Semua / Dipantau / Login
  terdeteksi** dan tombol urut **Urut nama ⇄ ↓ Urutan aktivitas**; tampilan
  Daftar memuat kolom status sesi, aktivitas terakhir, terakhir dibuka.

# Fitur #5 — Lain-lain (status)

## Perubahan tata letak (permintaan user, sebelum #5)

- **Sidebar jadi menu navigasi saja**: tombol Accounts, Proxy pool, VPS
  dipindah ke atas (tepat di bawah menu hamburger); kartu akun di sidebar
  dihapus (`AccountItem.tsx` dihapus) karena semua slot sudah ada di panel
  Accounts; badge update & versi aplikasi tetap di bawah sidebar.
- **+ Add account** dipindah ke toolbar panel Accounts (sebelah tombol
  Register) — membuat akun + popup koneksi seperti sebelumnya; popup koneksi,
  Change IP, dan konfirmasi sekarang dipusatkan di area konten
  (`.content-overlay`).
- **Logika kartu sidebar dipulihkan di kartu panel Accounts** (sempat hilang
  saat `AccountItem.tsx` dihapus): klik kartu = buka akun (highlight kartu
  aktif), tombol tidur/bangunkan (☾/☀), badge unread + titik status
  online/offline/tidur, rename inline (dobel-klik / ✎, Enter/blur simpan,
  Esc batal), buka jendela (⧉), detail slot (⋯), hapus (✕) dengan dialog
  konfirmasi; tombol yang sama juga ada di tampilan Daftar dan di detail slot.
- **Dropdown akun di sidebar (permintaan user)**:
  - Tombol panel Accounts sekarang berlabel **Dashboard**.
  - Di bawahnya ada tombol **Account** (ikon orang + jumlah akun + panah): klik membuka daftar akun **di dalam alur sidebar** (bukan dropdown melayang) sehingga Proxy pool/VPS terdorong ke bawah; daftar menampilkan kotak **cari akun** (fokus otomatis saat dibuka, filter nama/id, `Esc` menutup), avatar kecil + nama + titik status + badge unread; klik akun membuka/memfokuskan tabnya dari view mana pun lalu daftar menutup (pencarian di-reset). Klik Dashboard/Proxy pool/VPS juga menutup daftar.

- **Versi aplikasi**: versi Tauri sekarang **0.3.0** (lanjutan dari Electron
  terakhir 0.2.0 di `muse-core-bak/package.json`): `package.json`,
  `tauri.conf.json`, `src-tauri/Cargo.toml`, `package-lock.json`, `README.md`.
  `SidebarVersion` di sidebar + About di Pengaturan + judul jendela menampilkan
  `v0.3.0`. Selesai.
- **Periksa pembaruan in-app dari GitHub Releases** (banner Download / Nanti /
  Lewati versi) — belum dikerjakan; auto-update masih OFF.
- **Shortcut Ctrl/Cmd+1–4 pindah tab dashboard** — belum dikerjakan.
- **Ctrl/Cmd+F cari** — sudah ada di layar Akun.

## Perbaikan popup Change IP / koneksi (temuan user)

Masalah: saat user membuka panel Muse (pane konten dengan tab aktif), klik
**Change IP** dari header tab tidak memunculkan popup — popup hanya tampak bila
panel Dashboard (dock) sedang terbuka; dan isi popup hanya pilihan proxy pool,
tidak ada opsi VPS.

- **Penyebab**: view Muse adalah child window WebView2 native yang menutupi
  area konten; renderer hanya menang di area itu saat ada dock panel
  (`views-hidden`, z-index panel > view). Popup `.modal-overlay.content-overlay`
  dirender di renderer tapi tidak memarkir view native, jadi tertutup view
  Muse (kebetulan terlihat saat panel Dashboard terbuka). Diperbaiki di
  `App.tsx`: `hideViews` sekarang juga `true` selama dialog di atas konten
  terbuka (`proxy`, `changeIp`, `del`, `vpsHostkey`) sehingga view native
  diparkir dan popup selalu terlihat di tengah area konten, lalu view kembali
  saat popup ditutup.
- **Opsi VPS di popup** (`VpsQuickSection.tsx`, dipakai di `ChangeProxyModal`
  dan `ProxySetupModal`): blok **Rute VPS (global)** berisi badge status
  (Tidak aktif / Tersambung / Menghubungkan / Gagal), nama profil aktif, select
  profil VPS, keterangan "saat tunnel VPS aktif semua akun keluar lewat VPS dan
  proxy pool tidak dipakai", tombol **Sambungkan VPS** (memanggil `vps_connect`
  untuk profil terpilih; tunnel aktif memicu `reopen_on_new_route`/rute ulang
  otomatis) atau **Putuskan** saat online. Jika belum ada profil VPS tampil
  petunjuk "Belum ada profil VPS. Tambahkan di panel VPS."
- **Chip header tab/panel**: saat tunnel VPS online, chip menampilkan rute VPS
  (`<host> · VPS`, tooltip nama profil) menggantikan proxy pool/direct; ikon
  kunci pool disembunyikan karena rute VPS yang menang.
- ☑ `tsc --noEmit` · `npm run build` · smoke CDP dengan SOCKS5 lokal sementara:
  popup Change IP dari tab aktif (tanpa panel dock) tampil di tengah area konten
  (`views-hidden` aktif selama popup, hilang setelah ditutup), blok VPS ada di
  popup Change IP & Connection (+ Add account), sambung VPS dari popup →
  status online, chip tab berubah `127.0.0.1 · VPS`, putus → chip kembali
  `Direct`, tunnel online tetap membuat popup terlihat; `vps.json` uji dan
  `accounts.json` dipulihkan/dihapus.

## Status usage / quota per akun (permintaan user)

Latar belakang: pengguna tidak perlu membuka tiap akun untuk mengecek jatah
mana yang masih banyak.

- **Sumber data**: panel Usage di Muse Settings → General disuplai Next.js
  server action `fetchSubscriptionAction` (`POST /`, header `next-action:
  <hash build>`, `Accept: text/x-component`, `next-router-state-tree`, body
  `[{ includeAgreement: true }]`). Respons flight stream berisi `tier.name`,
  `usage.percentUsed`, `usage.resetsAt`, `usage.quotaStatus`, `statusSubtitle`,
  `usageRowLabel`, `usageRowValueLabel`, `topupRowLabel`,
  `topupRowValueLabel`, `topupBalance`/`topupTotal`.
- **Scan di WebView akun sendiri** (`src-tauri/src/usage.rs`): skrip
  dievaluasi lewat CDP `Runtime.evaluate` (`awaitPromise`) di view tab atau
  tab monitor tersembunyi akun (`monitor-<id>`) — memakai cookie, proxy pool,
  dan rute VPS akun tersebut, bukan HTTP Rust. Action id hash dicari saat
  runtime dari chunk `_next` yang memuat `fetchSubscriptionAction` (tidak
  di-hardcode) dan di-cache; cache dibuang bila scan gagal (mis. deploy baru).
- **Penyimpanan**: `AccountUsage` (camelCase) di `accounts.json` sebagai
  `account.usage`; `AccountPatch.usage` mendukung set/clear; perubahan
  memancarkan `accounts:changed` + `accounts:list-changed`.
- **Refresh**: scheduler `usage::spawn_scheduler` tiap 5 menit (mulai 25 dtk
  setelah start) memanggil `refresh_all` untuk akun login yang tidak tidur dan
  punya view hidup; poller profil memanggil `refresh_if_stale` (hanya bila
  belum ada snapshot atau umur > 10 menit); command `usage_refresh` untuk
  tombol manual (mengembalikan jumlah akun yang diperbarui).
- **UI**: kartu akun di panel Accounts menampilkan blok **Usage** — label plan,
  bar persentase terpakai (hijau/kuning ≥80%/merah bila habis), label
  `% used`, teks reset (`statusSubtitle`), dan baris token tambahan
  (`topupLabel` / `topupValueLabel`); detail slot menampilkan ringkasan yang
  sama; tampilan Daftar menambah kolom usage; tooltip menyertakan waktu
  pembaruan. Toolbar mendapat tombol **Reload usage** (sementara urutan kartu
  menjadi **Urut nama → ↓ Urutan aktivitas → ↓ Sisa jatah terbanyak** — akun
  dengan `percentUsed` terendah / sisa jatah terbanyak di atas, akun tanpa
  data paling bawah).
- ☑ `cargo test` (85 lulus: tambah 5 tes usage — parsing flight stream, JSON
  biasa + fallback tier, respons rusak, decode CDP envelope + error, parse ISO)
  · `npm run build` · smoke test CDP (tombol Reload usage → note "1 accounts
  refreshed", kartu Wakwaw menampilkan Free plan / 0% used / Weekly limit
  resets on Dec 27 / Additional tokens 0% used (1B tokens left), akun tanpa
  login tetap "—") · scheduler memuat ulang snapshot basi otomatis (updatedAt
  diperbarui setelah start) · data uji `accounts.json` dipulihkan.

## Refactor VPS ke model pool per akun (permintaan user)

Arah baru: VPS tidak lagi satu rute global di atas semua akun, melainkan
**per akun seperti proxy pool**. Tiap profil VPS bisa dipakai 1/2/3/.../10
akun sesuai pilihan pengguna, dengan **lock** (hanya akun itu yang boleh
memakai) dan **non-lock** (boleh dipakai bersama akun lain), plus status
terpakai/oleh siapa - persis semantik `ProxyStore`.

- **Model data**: `VpsProfile` (`vps.rs`) mendapat `lockAt`, `lockWaktu`,
  `dipakaiOleh`, `dipakai` (persisted di `vps.json`, serde default agar file
  lama tetap terbaca); `Account` (`accounts.rs`) mendapat `vpsId` (opsional,
  `None` = tanpa VPS). Store: `available_for`, `assign(profil, akun, lock)`,
  `set_lock` (tolak bila dipakai >1 akun), `release_account`,
  `release_account_except`, `retain_accounts` (dipanggil saat start),
  `delete` menolak profil yang masih dipakai/dikunci atau tunnelnya hidup.
  Tes Rust baru `binding_is_shared_unless_locked` (total 87 lulus).
- **Runner multi-tunnel** (`tunnel.rs`): `Tunnels` map `profileId -> Runner`
  (status/backend/port/backoff/hostkey/auto-retry masing-masing); `vps_connect`
  menyambung profil tertentu, `vps_disconnect(id?)` memutus satu profil atau
  semua, `vps_status(id?)`, `vps_statuses` mengembalikan status semua runner,
  hostkey prompt per profil (`profile_id` di `vps_answer_hostkey`, pending
  prompt tersimpan per profil), `supervisor_tick` memeriksa tiap runner
  (sleep/resume, health check port, retry), autoConnect saat start menyambung
  semua profil yang terikat akun. `vps.json` tetap kompatibel.
- **Rute per akun** (`route.rs`, `windows.rs`): `account_route(akun)` =
  `Route::Vps(port)` bila profil yang terikat ke akun itu sedang online, kalau
  tidak jatuh ke relay proxy pool / langsung milik akun itu sendiri. `view_args`
  memakai rute per akun. `route::sync_route` hanya membuka ulang
  (`reopen_accounts_for_route`) akun-akun yang terikat ke profil yang status
  online-nya berubah - akun lain tidak ikut ter-reload. `gate_for(akun)` dan
  `is_blocked(akun)`: "Wajib lewat VPS" sekarang per akun (hanya akun yang
  terikat ke profil VPS offline yang diblokir; akun tanpa VPS tetap jalan).
  `tabs.rs`/`monitor.rs` memarkir/menolak view hanya untuk akun yang blocked.
- **Command** (`main.rs`): `accounts_assign_vps(id, vpsId?, lock)` (pindah
  profil melepas ikatan lama; lock ditolak bila profil sedang dishare akun lain
  dengan alasan `shared`/`held`; mengembalikan `{ ok, account, vps }`),
  `vps_set_lock(id, lock)`, `vps_statuses`. Menghapus akun melepas ikatan/lock
  VPS-nya; `retain_accounts` membersihkan ikatan yatim saat start.
- **UI**: `App.tsx` menyimpan `vpsStatuses` (map status per profil dari
  `vps_statuses` + event `vps:status-changed`), `vpsRouteFor(accountId)` untuk
  chip header tab/panel (hanya akun itu yang menampilkan `<host> · VPS`),
  banner gate untuk akun terblokir (tombol menyambung profil akun itu).
  `VpsPanel.tsx`: tabel profil dengan kolom **Dipakai** (nama akun), tombol
  **kunci/buka** (`pool-lock`; tooltip nama akun + waktu), tombol
  connect/disconnect per profil, error per profil, dan aksi hapus dinonaktifkan
  saat profil dipakai/dikunci. `VpsQuickSection.tsx` di popup Connection/Change
  IP menjadi editor rute VPS **akun itu**: select profil (yang dikunci akun
  lain tidak ditawarkan; label `[Lock]`), status pemakaian, switch
  **Kunci VPS ke akun ini**, tombol Sambungkan/Putuskan, tombol
  Terapkan/Lepas VPS. `SlotPanel.tsx`: kartu & detail menampilkan jalur VPS
  akun + editor assign/lock di detail slot. `ProxyChip`/`TabBar`/`PanelHeaders`
  memakai rute per akun. Teks i18n ID/EN diperbarui (tidak lagi menyebut
  "global"). `VpsSettingsSection` memakai status per profil.
- ✓ `cargo test` (87 lulus) · `npm run build` (+ `tsc --noEmit`) · smoke CDP
  dengan dua proxy SOCKS5 lokal sementara (port 18080/18081): assign profil
  A ke Wakwaw + sambung, assign A juga ke Akun 2 (dipakai 2 akun), lock saat
  dishare ditolak, pindah Akun 2 ke profil B (A lepas dari Akun 2), lock A
  berhasil (`lockAt`, `lockWaktu`), Akun 2 ditolak `held` untuk profil A,
  dua tunnel online bersamaan dengan port berbeda, chip tab per akun
  (`127.0.0.1 · VPS` untuk masing-masing profil), popup Change IP menampilkan
  blok VPS akun itu (opsi A tanpa lock di Akun 2), disconnect profil B dari
  popup -> chip Akun 2 kembali `Direct` sementara Wakwaw tetap VPS, lepas VPS
  -> `free`, lock/unlock dari tabel VPS, gate `required` per akun (Akun 2
  ditolak + banner menyebut profil Tes B, tombol banner menyambung profil dan
  chip kembali VPS), lock/unlock/assign/lepas dari detail slot; `vps.json` uji
  dihapus dan `accounts.json` dipulihkan.

## World time per akun (permintaan user)

Popup Tambah akun (juga Change IP + detail slot) punya dropdown **zona waktu
(world time)** yang menentukan timezone yang dilaporkan view Muse akun itu
(`Intl`/`Date`), default mengikuti negara proxy/VPS (mis. proxy/VPS Singapore
-> `Asia/Singapore`).

- **Model**: `Account.timezone` (IANA id, kosong = otomatis ikut negara rute);
  `ProxyView.negara_lokasi` (negara keluar terverifikasi / tag);
  `VpsProfile.negara` (kode ISO 2 huruf, opsional, diisi di form VPS -
  diimpor Webshare otomatis dari `country_code`; juga kolom **Negara** di tabel
  VPS). Modul baru `timezone.rs`: peta negara -> zona (plus kota-kota tambahan untuk negara multi-zona, mis. ID/US/AU/RU),
  `for_country`, `normalize`, `resolve`, `options` (130 pilihan unik),
  `effective_for`/`auto_for` (override eksplisit -> negara profil VPS yang
  di-assign -> negara proxy pool akun -> ikut jam PC).
- **Penerapan**: CDP `Emulation.setTimezoneOverride` ke tiap view akun
  (tab, monitor tersembunyi, jendela berdiri) saat `PageLoad` mulai; view milik
  akun itu di-update langsung (tanpa reload) ketika timezone akun, negara
  profil VPS, binding VPS/proxy, atau status online tunnel berubah.
- **Command**: `accounts_timezones` -> `{ options, effective, explicit, auto }`
  per akun (termasuk akun yang belum dikonfirmasi untuk popup Tambah akun);
  `accounts_update` menerima `timezone` (divalidasi, string kosong = otomatis).
- **UI**: `TimezoneSelect.tsx` + `ui/timezone.ts` (opsi, jam live per detik,
  offset UTC). Dipasang di `ProxySetupModal` (Tambah akun, preview otomatis dari
  proxy yang dipilih / profil VPS yang dipilih di blok VPS), `ChangeProxyModal`
  (Change IP), dan detail slot `SlotPanel` (editor di atas editor VPS; kartu
  akun menambah baris **Jam** dengan jam live akun). Teks ID/EN baru
  (`tzLabel`, `tzAuto`, `tzHint`, `tzCard`, `vpsCountry*`, `tzSaved`).
- ✓ `cargo test` (90 lulus: tes baru timezone peta negara/override/opsi
  unik, validasi + heal `timezone` akun, validasi `negara` profil VPS) ·
  `npm run build` (`tsc --noEmit`) · smoke CDP dengan 2 proxy SOCKS5 lokal
  + server halaman lapor timezone: auto ikut negara VPS (SG -> `Asia/Singapore`,
  JP -> `Asia/Tokyo`) dan proxy pool (US -> `America/New_York`), override
  `Asia/Tokyo`/`Europe/London` diterapkan ke view berjalan (dilaporkan
  `Intl` halaman: Asia/Tokyo, Asia/Singapore, Europe/London) tanpa reload,
  zona tidak valid ditolak, kosong -> otomatis lagi, dropdown di popup Tambah
  akun (auto jadi New York setelah pilih proxy US / SG setelah pilih profil VPS
  SG, jam live ikut berubah), Change IP, detail slot (jam + pick), kolom Negara
  di tabel VPS + field di form VPS; data uji `vps.json` dihapus dan
  `accounts.json` dipulihkan.
- **Auto-deteksi negara VPS + penempatan dropdown (permintaan user)**: saat
  tunnel sebuah profil online (dan saat tombol **Tes IP keluar**), negara IP
  keluar dibaca lewat port SOCKS profil lalu disimpan sebagai `negara`
  (`negaraOtomatis: true`, event `vps:state-changed`) - negara yang diisi
  manual user tidak pernah ditimpa, negara kosong/otomatis ikut terdeteksi
  ulang; tabel VPS menandai negara otomatis dengan badge kecil. Di popup
  Tambah akun / Change IP, dropdown **Zona waktu** dipindah ke bawah blok VPS
  + baris sumber ("Otomatis dari VPS: Auto SG (SG)" / "Otomatis dari proxy:
  host:port (SG)" / "ikut jam PC"), jadi jelas zona mengikuti VPS maupun proxy.
  ✓ `cargo test` (91 lulus: tes `exit_country_is_detected_without_overwriting_manual`)
  · `npm run build` · smoke CDP dengan SOCKS5 lokal (profil tanpa negara ->
  deteksi `SG` lalu zona akun `Asia/Singapore`, edit manual `US` menang saat
  reconnect, profil JP terdeteksi `JP`, sumber + urutan dropdown di popup dan
  detail slot, pick manual lewat Change IP); `vps.json` uji dihapus,
  `accounts.json`/`pool.json` dipulihkan.

## Perbaikan popup koneksi, sidebar rail, dan checker rute (permintaan user)

Tiga perubahan atas permintaan user (setelah world time + auto-deteksi negara VPS):

- **Popup Tambah akun / Change IP** (`ProxySetupModal.tsx`,
  `ChangeProxyModal.tsx`, `VpsQuickSection.tsx`):
  - Blok **Proxy** punya switch on/off di baris judul (sejajar label "Proxy" di
    kanan); switch off = dropdown nonaktif, hint "Koneksi langsung (tanpa
    proxy)", dan Connect mengirim rute direct.
  - Blok **VPS** (`VpsQuickSection`, kini presentational: draft `enabled` /
    `profileId` / `lock` dipegang popup) punya switch on/off di kanan badge
    status ("Inactive" saat off; dropdown + lock redup).
  - Tombol lama "Lanjut tanpa proxy", "Konfirmasi", "Sambungkan VPS", "Terapkan
    VPS" / "Lepas VPS" dihapus. Di bawah dropdown timezone sekarang ada dua
    tombol: **[Lanjut tanpa proxy/VPS]** (langsung, rute direct) dan
    **[Connect]** (menerapkan binding VPS + lock bila switch VPS on, menyambung
    tunnel profil VPS bila belum online, lalu memasang proxy pool / direct; popup
    Change IP memakai alur yang sama untuk mengganti proxy + binding VPS).
  - Timezone tetap di bawah blok VPS dengan baris sumber; preview-nya mengikuti
    switch proxy/VPS dan profil/proxy yang dipilih.
- **Sidebar di-hide jadi rail ikon** (`styles.css`, `tabs.rs`): saat
  `sidebarHidden`, sidebar tidak lagi hilang total (margin negatif) melainkan
  menyempit jadi rail 58px (`.app.sidebar-collapsed { --sidebar-width: 58px }`)
  sehingga semua offset (toolbar, tab bar, panel, modal, gate) ikut 58px;
  tombol Dashboard / Account / Proxy pool / VPS tetap tampil sebagai ikon
  (label, jumlah, daftar akun, versi, badge update disembunyikan) dan tetap bisa
  diklik (tooltip = label). `Tabs::set_sidebar_width` memakai 58px untuk
  collapsed agar view Muse tidak tumpang tindih dengan rail; event settings tetap
  menggambar ulang tata letak.
  - Uji: `cargo test` (92 lulus: tes baru `exit_details_reads_ip_country_and_city`)
    · `npm run build` · smoke CDP: rail 58px, toolbar/tab bar/panel mulai x=58,
    tombol nav masuk hit-test + bisa membuka Dashboard, versi/badge tersembunyi,
    sidebar kembali 260px saat ditampilkan; popup Tambah akun (switch proxy off
    menonaktifkan dropdown + hint, switch VPS on -> badge Inactive, Connect tanpa
    profil VPS menolak dengan pesan, Next without proxy/VPS membuat akun direct
    dan membuka tab, Connect dengan proxy lokal + profil VPS menyambung tunnel,
    bind + lock, membuka tab lewat VPS, auto-deteksi negara SG lalu sumber zona
    "Automatic from VPS: Local SG (SG)" + jam Singapore; Change IP: switch proxy,
    switch VPS, footer baru); data uji `vps.json` dihapus, `accounts.json` /
    `pool.json` / `settings.json` dipulihkan.
- **Checker status IP / lokasi / timezone sebelum masuk Muse**
  (`RouteCheckModal.tsx`, `accounts_check_route` di `main.rs`,
  `proxies::exit_details_through`): saat akun dibuka pertama kali dalam sesi
  (dari kartu Dashboard, daftar, sidebar, atau "Buka di jendela baru") dan bukan
  akun yang diblokir "Wajib lewat VPS", core membaca IP keluar + negara + kota
  lewat rute akun itu (tunnel VPS online -> port SOCKS profil; proxy pool ->
  upstream entry; direct -> koneksi langsung) memakai lookup yang sama
  (ipinfo.io / ipwho.is / ipapi.is), lalu dialog menampilkan **Rute** (dengan
  tautan Ganti IP), **IP keluar**, **Lokasi** (nama negara + kode + kota), dan
  **Zona waktu** (jam live, kota, IANA, offset UTC, sumber: otomatis dari rute
  atau jam PC) + tombol **Cek ulang** dan **Buka Muse**. Selama dialog terbuka
  view Muse diparkir (`hideViews`); setelah "Buka Muse" akun diingat sudah
  dikonfirmasi untuk sesi itu (klik berikutnya langsung fokus tab). Ganti rute
  lewat Change IP menghapus ingatan konfirmasi akun itu sehingga cek muncul lagi.
  Akun baru yang dibuat lewat popup Tambah akun sudah dikonfirmasi di popup
  sehingga langsung terbuka tanpa cek ulang. Tombol "Connect" dari popup
  Change IP tetap memakai alur `changeAccountProxy` (probe + rollback) dan cek
  rute muncul lagi saat akun dibuka berikutnya; Buka Muse pada dialog tersedia
  untuk semua akun.

## Perbaikan "Tes IP keluar" di form VPS (temuan user)

Keluhan: tombol **Tes IP keluar** di popup Tambah VPS tidak mengeluarkan hasil.
Penyebab: tombolnya dinonaktifkan selama profil belum punya status tunnel
`online` (`disabled={busy || !selectedOnline}`) dan hasil hanya dirender
sebagai status sekali tampil; klik saat tombol mati tidak memberi umpan balik.

- **Tombol selalu aktif** (`VpsPanel.tsx`): ada status `exitBusy` sendiri,
  label berubah "Mengecek IP keluar..." dan baris status tampil selama tes
  berjalan; hasil sukses/gagal selalu muncul di popup (termasuk untuk profil
  baru) sampai popup ditutup.
- **Profil baru / SSH**: kalau profil belum tersimpan, form disimpan diam-diam
  dulu (popup tetap terbuka, jadi tombol Tes IP keluar sekarang berarti profil
  baru ikut tersimpan); untuk mode SSH tunnel disambungkan dulu baru IP keluar
  dibaca lewat port SOCKS tunnel (prompt fingerprint tetap muncul bila perlu).
- **Mode SOCKS5 / HTTP**: command baru `vps_test_exit_ip_draft` (`main.rs`)
  membaca IP keluar langsung dari nilai form (host/port/user/password di form,
  fallback ke secret tersimpan milik profil yang diedit) tanpa perlu tunnel
  dulu; bila profil sudah tersimpan dan tes sukses, negara hasil deteksi ikut
  disimpan (`set_detected_country` + `vps:state-changed` + re-apply timezone
  akun terikat). Profil yang sedang online tetap memakai `vps_test_exit_ip`
  lewat port tunnel.
- ✓ `cargo test` (92 lulus) · `npm run build` · smoke CDP dengan proxy SOCKS5
  lokal (exit SG): popup Tambah VPS mode SOCKS5 + host/port diisi → Tes IP
  keluar menampilkan "Exit IP: 10.9.9.9 · SG", profil tersimpan + popup pindah
  ke Edit tanpa tertutup, klik kedua tetap menampilkan hasil yang sama; profil
  uji dihapus, `accounts.json`/`pool.json`/`settings.json` dipulihkan.

## Popup VPS: "Tes koneksi" menggantikan "Simpan & Hubungkan" (permintaan user)

Perilaku popup Tambah/Edit VPS sekarang:

- Tombol **Simpan & Hubungkan** dihapus, diganti **Tes koneksi** di posisi
  pertama (`vpsTestConnect` / `vpsTestingConnect` / `vpsConnectOk` /
  `vpsConnectFailed` di `i18n.ts`; kelas `.modal-btn.ok` hijau di
  `styles.css`).
- **Tes koneksi** mengecek host/user/password dari isian form tanpa menyimpan
  profil:
  - Mode **SSH**: command baru `vps_test_connect_draft` (`main.rs`) membuat
    profil sementara `__test__*` (`vps::test_profile`, validasi sama seperti
    `save_profile`) lalu `tunnel::connect_manual`; setelah selesai tunnel
    diputus, runner dihapus (`Tunnels::remove`), folder askpass sementara
    dibersihkan (`tunnel::cleanup_askpass`). Password form dipakai lebih dulu,
    fallback ke secret tersimpan saat edit profil. Prompt fingerprint tetap
    muncul bila host belum dikenal.
  - Mode **SOCKS5 / HTTP**: `vps_test_exit_ip_draft` sekarang melakukan cek
    koneksi + auth cepat (timeout 8 dtk ke `ipinfo.io:80` lewat proxy) sebelum
    lookup, jadi password salah / host mati langsung gagal dengan pesan jelas
    ("socks5: upstream rejected credentials", "connection refused",
    "proxy tidak menjawab (timeout)"); lookup dibatasi 25 dtk.
  - Hasil sukses: tombol jadi hijau bertuliskan **Connected** + baris hijau
    "Connected - <ip> · <negara>" (untuk SOCKS/HTTP); hasil gagal: tombol merah
    **Connection failed** + baris error merah. Mengubah field koneksi (mode,
    host, port, user, auth, key, secret) mereset hasil tes.
- **Simpan** tetap ada; tombol berubah biru (`primary`) setelah Tes koneksi
  sukses, dan menekan Simpan menyimpan profil lalu **menutup popup** (tanpa
  connect otomatis).
- Field **Username** sekarang tampil di semua mode (label "Username SSH" untuk
  SSH, "Username proxy (opsional)" untuk SOCKS5/HTTP) karena mode proxy juga
  butuh user/password.
- ✓ `cargo test` (92 lulus) · `npm run build` · smoke CDP dengan mock SOCKS5
  lokal: password salah → tombol merah + pesan credentials ditolak; password
  benar → tombol hijau "Connected" + Simpan biru; Simpan menutup popup dan
  profil tersimpan; edit profil + port mati → merah, port benar → hijau lagi;
  mode SSH ke port mati → merah "Connection refused" tanpa meninggalkan profil
  atau folder askpass; data uji dipulihkan dari backup.

## Perbaikan hapus akun dari kartu (temuan user: akun aktif harus 2x klik)

Keluhan: tombol hapus (X) di kartu akun terasa harus diklik dua kali / kartu
tidak langsung hilang saat akun yang sedang aktif (punya tab/view Muse).

Penyebab:
1. `accounts_remove` menutup view akun lalu menunggu profile WebView2 lepas
   (sampai 5 detik) sebelum menghapus record, sehingga UI baru berubah setelah
   proses itu selesai; selagi menunggu dialog sudah tertutup dan kartu masih
   tampak -> terasa perlu klik kedua.
2. View monitor latar (`monitor-<id>`) memakai folder profil yang sama dengan
   akun; `accounts_remove` tidak menghentikannya lebih dulu sehingga folder
   tidak bisa dihapus dan tetap tertinggal (mengunci pembukaan akun berikutnya).
3. Tab ditutup lewat task async (20 ms) tanpa ditunggu sebelum wipe folder.

Perbaikan:
- `ui/App.tsx` (`commitDelete`): begitu tombol Hapus di dialog dikonfirmasi,
  dialog ditutup dan kartu + `activeId` + ingatan route-check akun langsung
  dibuang dari state (optimistic), lalu `accounts_remove` jalan di latar dan
  daftar di-refresh.
- `monitor.rs`: `Monitor::stop_account` (lepas entry, batalkan spawn tertunda,
  tutup view `monitor-<id>`, lepas relay) dan `stop_account_and_wait`;
  entry monitor didaftarkan sebelum view dibuat supaya stop saat spawn masih
  menunggu relay tetap membatalkan.
- `tabs.rs`: `close_for_account_and_wait` menunggu view tab benar-benar
  hilang sebelum folder profil disentuh.
- `main.rs` (`accounts_remove`, `accounts_cancel`): hentikan monitor dulu,
  tutup jendela + tab (dengan menunggu), hapus record/binding, `notify_list_changed`
  + buka akun berikutnya, baru wipe folder profil di task latar dengan retry
  (80 x 250 ms) sampai berhasil.
- ✓ `cargo test` (92 lulus) · `npm run build` · smoke CDP: akun login (Bejo,
  punya view monitor) dan akun aktif dengan tab terbuka: satu klik X -> dialog
  konfirmasi, satu klik Hapus -> kartu langsung hilang (~0.3 dtk), monitor
  berhenti, folder sesi terhapus di latar, tanpa error stderr; data uji
  dipulihkan.

## Perbaikan popup Change IP: Connect tanpa umpan balik (temuan user)

Keluhan: klik akun yang sudah login (muncul cek rute dengan lokasi Jakarta),
lalu Ganti IP -> Connect: tidak ada output dan popup hilang tanpa hasil.

Penyebab:
1. Connect di popup Change IP bisa menunggu lama (menyambung tunnel SSH VPS
   bisa belasan detik, lalu `accounts_change_proxy` mem-probe proxy baru
   secara sinkron sebelum menjawab) sementara popup hanya menonaktifkan tombol
   tanpa pesan progres apa pun; setelah selesai popup langsung menutup tanpa
   memperlihatkan hasil IP/lokasi baru.
2. `applyVpsRoute` di popup Change IP selalu memanggil `assignAccountVps`
   meskipun profil VPS + lock tidak berubah, sehingga view akun ditutup dan
   dibuka ulang tanpa perlu.
3. `close_views_for_route` mematikan SEMUA view monitor (bukan hanya akun
   yang terdampak), dan view monitor yang lahir bersamaan dengan view tab
   akun saling berebut folder profil WebView2 yang sama (error
   `HRESULT(0x8007139F)`, monitor gagal dibuat).

Perbaikan:
- **Progres di popup** (`ChangeProxyModal.tsx`, `ProxySetupModal.tsx`,
  `i18n.ts`): saat Connect berjalan muncul baris spinner + status
  ("Menyambungkan VPS <nama>...", "Mengganti IP dan mengecek koneksi..."),
  tombol berubah "Menghubungkan...". Connect sekarang selalu aktif dan
  menampilkan pesan "Pilih proxy dari pool..." bila proxy on tanpa pilihan.
- **Hasil langsung terlihat** (`App.tsx` `finishChangeIp`): setelah Change IP
  sukses, dialog cek rute langsung dibuka untuk akun itu sehingga IP keluar /
  lokasi / zona waktu baru (mis. US - Los Angeles) tampil dan tinggal klik
  **Buka Muse**; ingatan konfirmasi rute akun tetap dihapus.
- **Tidak re-assign binding yang sama** (`ChangeProxyModal.tsx`): kalau profil
  VPS + status lock sama dengan yang sudah terpasang, `assignAccountVps`
  dilewati (tidak menutup/buka view akun tanpa perlu).
- **Probe setelah Change IP di latar** (`main.rs` `accounts_change_proxy`):
  probe entry pool baru dijalankan di task terpisah sehingga command langsung
  menjawab dan popup cepat tertutup.
- **Monitor vs tab tidak berebut folder profil** (`main.rs`, `monitor.rs`):
  `accounts_show` dan `reopen_account_views` menghentikan view monitor akun
  itu dulu (`stop_account_and_wait`), `close_views_for_route` hanya
  menghentikan monitor akun yang terdampak, `Monitor::spawn` menunggu folder
  profil dilepas (`wait_profile_released` 8 dtk) sebelum membuat view, dan
  bila view monitor gagal dibuat, entry dibuang lalu dicoba ulang (retry).
- ✓ `cargo test` (92 lulus) · `npm run build` · smoke CDP: klik Bejo -> cek
  rute "Direct · 192.0.2.33 · Indonesia (ID) — Jakarta" -> Change IP -> pilih
  proxy pool -> Connect: popup menampilkan "Menyambungkan VPS Singapore..." lalu
  "Mengganti IP dan mengecek koneksi...", popup tertutup dan dialog cek rute
  muncul dengan "VPS: Singapore · 203.0.113.57 · Singapore (SG) — Singapore";
  skenario VPS dimatikan: cek rute muncul "Proxy pool: 198.51.100.10:26618 ·
  198.51.100.20 · United States (US) — Los Angeles · New York (UTC-5)"; Buka
  Muse membuka tab aktif, monitor berhenti saat tab terbuka, tanpa error
  stderr; data uji dipulihkan.
