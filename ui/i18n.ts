import type { Language } from './types'

/** All user-facing strings. Kept flat and typed so both languages stay in sync. */
export type Dict = {
  // Akun & jalur
  addAccount: string
  neverProbed: string
  connection: string
  reconnectTitle: string
  popupProxy: string
  popupDirect: string
  popupPickHint: string
  popupPoolEmpty: string
  popupLock: string
  popupLockHint: string
  popupCountry: string
  popupHeld: string
  lockLimit: string
  // Pool: who holds / locked
  colLock: string
  changeIp: string
  changeIpNow: string
  reopenPopup: string
  changeIpFailed: string
  changeIpMissing: string
  chipDirect: string
  changeVpsNone: string
  changeVpsWins: string
  vpsRouteLabel: string
  nextWithoutProxyVps: string
  connect: string
  connectBusy: string
  changeIpConnectingVps: (name: string) => string
  changeIpApplying: string
  popupProxyOffHint: string
  routeCheckTitle: string
  routeCheckSub: string
  routeCheckChecking: string
  routeCheckIp: string
  routeCheckLocation: string
  routeCheckTimezone: string
  routeCheckRoute: string
  routeCheckRouteVps: string
  routeCheckRouteProxy: string
  routeCheckRouteDirect: string
  routeCheckPcClock: string
  routeCheckRetry: string
  routeCheckOpen: string
  routeCheckError: string
  routeCheckFailed: string
  routeCheckTimezoneHint: string
  changeVpsEmpty: string
  changeVpsPick: string
  changeVpsLock: string
  changeVpsLockHint: string
  changeVpsHeld: string
  changeVpsStatusFree: string
  changeVpsStatusUsed: string
  changeVpsStatusLocked: string
  changeVpsSharedLockBlocked: string
  tzLabel: string
  tzAuto: string
  tzPcClock: string
  tzHint: string
  tzAutoShort: string
  localeAuto: string
  tzSourceVps: string
  tzSourceProxy: string
  tzSourcePc: string
  tzSourceCurrent: string
  tzSourceNoCountry: string
  loggedIn: string
  removeAccount: string
  removeTitle: (label: string) => string
  removeMessage: string
  removeConfirm: string
  removeFailed: string
  cancel: string
  // Settings
  settingsTitle: string
  theme: string
  themeDark: string
  themeLight: string
  themeSystem: string
  language: string
  languageId: string
  languageEn: string
  notifications: string
  notificationsHint: string
  autostart: string
  autostartHint: string
  close: string
  about: string
  backupTitle: string
  backupUndo: string
  backupPassword: string
  backupPasswordConfirm: string
  backupPasswordRestore: string
  backupPickedFile: (name: string) => string
  backupPickAnother: string
  backupPasswordPlaceholder: string
  backupPasswordHint: string
  backupPasswordShort: string
  backupPasswordMismatch: string
  backupUndone: string
  backupCanceled: string
  backupConfirmTitle: string
  backupConfirmUndo: string
  backupNoteUndo: string
  mrbakDesc: string
  mrbakExport: string
  mrbakImport: string
  mrbakExportTitle: string
  mrbakImportTitle: string
  mrbakConfirmExport: string
  mrbakConfirmImport: string
  mrbakReplace: string
  mrbakReplaceHint: string
  mrbakExported: (accounts: number, proxies: number, path: string) => string
  mrbakImported: (accounts: number, proxies: number) => string
  guideTitle: string
  updateCheck: string
  updateChecking: string
  updateLatest: (version: string) => string
  updateAvailableText: (version: string) => string
  updateNone: string
  updateOpen: string
  // Toolbar
  reload: string
  toggleSite: string
  closePanel: string
  loading: string
  // Tabs
  closeTab: string
  updateAvailable: (v: string) => string
  // Banner wajib lewat VPN
  vpsRequiredBanner: (name: string) => string
  vpsConnectNow: string
  vpsConnecting: string
  vpsFailed: string
  vpsNoProfile: string
  // VPN
  vpsOnline: string
  vpsOff: string
  vpsActiveBanner: string
  vpsAutoConnect: string
  vpsAutoConnectHint: string
  vpsError: string
  accountEmail: string
  accountEmailPlaceholder: string
  accountEmailHint: string
  accountEmailInvalid: string
  accountEmailTaken: (name: string, position: string) => string
  accountEmailAlias: (name: string, position: string) => string
  linkOpenedExternal: (host: string) => string
  linkOpenFailed: (host: string) => string
  gridAddAccount: string
  gridAddProxy: string
  gridAddVpn: string
  gridInfoLabel: string
  gridAccountsAwake: string
  gridOf: (a: number, b: number) => string
  gridAllAwake: string
  gridSleepingNames: (names: string) => string
  gridNoAccountsYet: string
  gridProxyWebshare: string
  gridProxyLeft: (v: string) => string
  gridProxyQuotaOf: (v: string) => string
  gridProxyNone: string
  gridProxyUnread: string
  gridVpnNone: string
  gridVpnOff: string
  gridVpnOn: string
  gridVpnConnecting: string
  gridVpnUsedBy: (names: string) => string
  gridVpnAddHint: string
  gridYourAccounts: string
  gridAwake: string
  gridAsleep: string
  gridRouteDirect: string
  gridRouteProxy: string
  gridLastExitIp: string
  gridTodayProxy: (v: string) => string
  gridTodayVpn: (v: string) => string
  gridTodayData: (v: string) => string
  gridOpenChat: string
  gridAccountMenu: (name: string) => string
  gridEmptyTitle: string
  gridEmptyBody: string
  gridBackToClaude: string
  gridSwitchAccount: (name: string) => string
  gridSpeedTest: string
  gridChangeRoute: string
  gridTzLanguage: string
  gridChangeAvatar: string
  gridRename: string
  gridTechDetail: string
  gridSleep: string
  gridWake: string
  gridDeleteAccount: string
  gridNavBack: string
  gridNavForward: string
  gridNavReload: string
  gridNavHome: string
  gridNavSite: string
  gridSplitOn: string
  gridSplitOff: string
  gridNewTab: string
  gridCloseTab: string
  gridOpenWindow: string
  gridAddAccountTitle: string
  gridAddAccountBody: string
  gridAccountName: string
  gridAccountNameHint: string
  gridAddProxyTitle: string
  gridAddProxyBody: string
  gridGroupName: string
  gridApiKey: string
  gridApiKeyHint: string
  gridConnect: string
  gridConnecting: string
  gridProxyAdded: (name: string) => string
  gridAddVpnTitle: string
  gridAddVpnBody: string
  gridProfileName: string
  gridProfileNameHint: string
  gridCountry: string
  gridSaveVpn: string
  gridSaving: string
  gridVpnSaved: (name: string) => string
  gridExistingProfiles: string
  gridDisconnect: string
  gridDeleteProfile: string
  gridClickDetail: string
  gridProxyDetailTitle: string
  gridGroupLeft: string
  gridGroupUsed: string
  gridGroupQuota: string
  gridGroupReset: string
  gridGroupProxies: (n: number) => string
  gridRefresh: string
  gridEdit: string
  gridDeleteGroup: string
  gridRekey: string
  gridNewApiKey: string
  gridNoGroups: string
  gridWgConf: string
  gridWgConfHint: string
  gridWgConfKeep: string
  gridWgPickFile: string
  gridCancelEdit: string
  gridRenameTitle: string
  gridSave: string
  gridTzTitle: string
  gridTzBody: string
  gridAvatarTitle: string
  gridAvatarColor: string
  gridAvatarPhotoPick: string
  gridAvatarPhotoRemove: string
  gridDetailTitle: string
  gridDetailRoute: string
  gridDetailLogin: string
  gridDetailLoggedIn: string
  gridDetailLoggedOut: string
  gridDetailEmail: string
  gridDetailTimezone: string
  gridDetailLocale: string
  gridDetailLastOpened: string
  gridDetailUsage: string
  gridAuto: string
  gridSpeedTitle: string
  gridSpeedRunning: string
  gridSpeedLatency: (ms: number) => string
  gridSpeedNoLatency: string
  gridSpeedFailed: string
  gridAboutBody: string
  gridVersion: (v: string) => string
}

const id: Dict = {
  addAccount: 'Tambah akun',
  neverProbed: 'Belum pernah diprobe',
  connection: 'Pilih jalur akun',
  reconnectTitle: 'Sambungkan ulang akun',
  popupProxy: 'Proxy',
  popupDirect: 'Tanpa proxy (langsung)',
  popupPickHint: 'Pilih proxy, lalu kunci bila akun ini harus tetap di IP itu.',
  popupPoolEmpty: 'Belum ada proxy.\nTambahkan lewat + Proxy di beranda.',
  popupLock: 'Kunci IP',
  popupLockHint: 'Proxy terkunci untuk akun ini; tidak ditawarkan ke akun lain.',
  popupCountry: 'Negara',
  popupHeld: 'Proxy ini sedang dipakai akun lain.',
  lockLimit: 'Sudah ada proxy yang dikunci di sesi ini. Buka kunci proxy itu dulu kalau ingin mengunci yang lain.',
  colLock: 'Kunci',
  changeIp: 'Ganti jalur (proxy/VPN)',
  changeIpNow: 'Sekarang',
  reopenPopup: 'Buka popup koneksi lagi',
  changeIpFailed: 'Proxy baru tidak bisa dipakai. Akun tetap di proxy lama.',
  changeIpMissing: 'Proxy yang dipilih tidak ada lagi di pool.',
  chipDirect: 'Langsung',
  changeVpsNone: 'Tanpa VPN (pool proxy / langsung)',
  changeVpsWins: 'Akun ini keluar lewat VPN saat profilnya terhubung; kalau belum, akun memakai proxy / jaringan langsung.',
  vpsRouteLabel: 'Jalur VPN',
  nextWithoutProxyVps: 'Lanjut tanpa proxy/VPN',
  connect: 'Connect',
  connectBusy: 'Menghubungkan...',
  changeIpConnectingVps: (name) => `Menyambungkan VPN ${name}...`,
  changeIpApplying: 'Mengganti IP dan mengecek koneksi...',
  popupProxyOffHint: 'Toggle proxy mati: akun ini tidak memakai pool proxy.',
  routeCheckTitle: 'Cek koneksi sebelum buka Muse',
  routeCheckSub: 'Konfirmasi IP keluar, lokasi, dan zona waktu akun ini:',
  routeCheckChecking: 'Mengecek IP keluar, lokasi, dan zona waktu lewat rute akun...',
  routeCheckIp: 'IP keluar',
  routeCheckLocation: 'Lokasi',
  routeCheckTimezone: 'Zona waktu',
  routeCheckRoute: 'Rute',
  routeCheckRouteVps: 'VPN',
  routeCheckRouteProxy: 'Pool proxy',
  routeCheckRouteDirect: 'Langsung (direct)',
  routeCheckPcClock: 'Jam PC ini (belum ada negara rute)',
  routeCheckRetry: 'Cek ulang',
  routeCheckOpen: 'Buka Muse',
  routeCheckError: 'Gagal mengecek IP keluar lewat rute ini. Coba cek ulang atau ganti rute.',
  routeCheckFailed: 'Gagal mengecek rute',
  routeCheckTimezoneHint: 'Zona waktu yang dipakai halaman Muse akun ini.',
  changeVpsEmpty: 'Belum ada profil VPN. Tambahkan lewat + VPN di beranda.',
  changeVpsPick: 'Pilih profil VPN dulu untuk menyambungkan.',
  changeVpsLock: 'Kunci VPN ke akun ini',
  changeVpsLockHint: 'Kalau dikunci, akun lain tidak bisa memakai VPN ini.',
  changeVpsHeld: 'VPN ini dikunci untuk akun lain.',
  changeVpsStatusFree: 'Bebas dipakai akun mana pun',
  changeVpsStatusUsed: 'Dipakai akun lain (tetap bisa dipakai bersama)',
  changeVpsStatusLocked: 'Dikunci untuk akun ini',
  changeVpsSharedLockBlocked: 'VPN ini sedang dipakai akun lain. Lepas dulu untuk mengunci.',
  loggedIn: 'Terhubung',
  removeAccount: 'Hapus akun',
  removeTitle: (label) => `Hapus akun "${label}"?`,
  removeMessage: 'Semua data login untuk akun ini akan dihapus permanen.',
  removeConfirm: 'Hapus',
  removeFailed: 'Gagal menghapus akun.',
  cancel: 'Batal',
  settingsTitle: 'Pengaturan',
  theme: 'Tema',
  themeDark: 'Gelap',
  themeLight: 'Terang',
  themeSystem: 'Sistem',
  language: 'Bahasa',
  languageId: 'Indonesia',
  languageEn: 'English',
  notifications: 'Notifikasi',
  notificationsHint: 'Muncul saat app di-minimize / di tray',
  autostart: 'Jalankan otomatis saat Windows menyala',
  autostartHint: 'MuseRoom terbuka sendiri saat login ke Windows.',
  close: 'Tutup',
  about: 'Tentang',
  backupTitle: 'Cadangan',
  backupUndo: 'Batalkan restore terakhir',
  backupPassword: 'Password backup',
  backupPasswordConfirm: 'Ulangi password backup',
  backupPasswordRestore: 'Password file backup',
  backupPickedFile: (name) => `File dipilih: ${name}`,
  backupPickAnother: 'Pilih file lain',
  backupPasswordPlaceholder: 'Minimal 8 karakter',
  backupPasswordHint: 'Password ini tidak disimpan di mana pun. Tanpa password yang sama, file backup tidak bisa dibuka.',
  backupPasswordShort: 'Password minimal 8 karakter.',
  backupPasswordMismatch: 'Konfirmasi password tidak sama.',
  backupUndone: 'Restore terakhir dibatalkan.',
  backupCanceled: 'Dibatalkan.',
  backupConfirmTitle: 'Konfirmasi backup',
  backupConfirmUndo: 'Kembalikan data ke kondisi sebelum restore terakhir?',
  backupNoteUndo: 'Hanya tersedia setelah restore; salinan undo disimpan sekali.',
  mrbakDesc: 'Cadangan seragam HP dan PC (.mrbak): ekspor di sini bisa diimpor di MuseRoom Android, dan sebaliknya. Sesi login tidak ikut; sesudah impor login tiap akun sekali.',
  mrbakExport: 'Ekspor .mrbak (HP/PC)',
  mrbakImport: 'Impor .mrbak (HP/PC)',
  mrbakExportTitle: 'Ekspor cadangan .mrbak',
  mrbakImportTitle: 'Impor cadangan .mrbak',
  mrbakConfirmExport: 'Buat berkas .mrbak terenkripsi kata sandi ini? Berkas yang sama bisa dibuka di HP dan PC.',
  mrbakConfirmImport: 'Impor isi cadangan ini? Gabung melewati akun bernama sama; salinan undo otomatis disimpan.',
  mrbakReplace: 'Ganti semua data',
  mrbakReplaceHint: 'Mati = gabung dengan data sekarang. Nyala = data sekarang diganti isi cadangan.',
  mrbakExported: (accounts, proxies, path) => `Cadangan .mrbak tersimpan (${accounts} akun, ${proxies} proxy): ${path}`,
  mrbakImported: (accounts, proxies) => `Cadangan .mrbak diimpor: ${accounts} akun baru, ${proxies} proxy baru. Login tiap akun sekali lagi.`,
  guideTitle: 'Panduan',
  updateCheck: 'Cek update',
  updateChecking: 'Mengecek…',
  updateLatest: (version) => `Sudah versi terbaru (v${version}).`,
  updateAvailableText: (version) => `Update tersedia: v${version}. Unduh installernya lalu pasang menimpa, data tetap.`,
  updateNone: 'Belum ada rilis update yang diterbitkan.',
  updateOpen: 'Buka halaman unduh',
  reload: 'Muat ulang',
  toggleSite: 'Ganti muse.ai / meta.ai',
  closePanel: 'Tutup panel',
  loading: 'Memuat…',
  closeTab: 'Tutup tab',
  updateAvailable: (v) => `Pembaruan ${v} tersedia…`,
  vpsRequiredBanner: (name) => `Mode wajib VPN aktif. Profil VPN: ${name}.`,
  vpsConnectNow: 'Sambungkan VPN',
  vpsConnecting: 'Menyambungkan VPN…',
  vpsFailed: 'Tunnel VPN gagal tersambung.',
  vpsNoProfile: 'Belum ada profil VPN terpilih.',
  vpsOnline: 'Tersambung',
  vpsOff: 'Tidak aktif',
  vpsActiveBanner: 'Tunnel sedang aktif —',
  vpsAutoConnect: 'Sambungkan otomatis & tetap aktif di latar belakang',
  vpsAutoConnectHint: 'Pertahankan tunnel saat jendela ditutup ke tray.',
  vpsError: 'Gagal',
  tzLabel: 'Zona waktu (world time)',
  tzAuto: 'Otomatis (ikut negara proxy/VPN)',
  tzPcClock: 'Jam PC ini',
  tzHint: 'Dipakai halaman Muse akun ini saat membaca jam & tanggal; otomatis ikut negara proxy/VPN kalau tidak dipilih manual.',
  tzAutoShort: 'otomatis',
  localeAuto: 'Otomatis (ikut negara jalur)',
  tzSourceVps: 'Otomatis dari VPN',
  tzSourceProxy: 'Otomatis dari proxy',
  tzSourcePc: 'Otomatis: belum ada negara VPN/proxy - ikut jam PC',
  tzSourceCurrent: 'Otomatis dari rute akun saat ini',
  tzSourceNoCountry: 'negara VPN belum terdeteksi',
  accountEmail: 'Email akun',
  accountEmailPlaceholder: 'nama@contoh.com',
  accountEmailHint: 'Dipakai untuk cek email kembar dan isi otomatis di halaman login Muse.',
  accountEmailInvalid: 'Format email tidak valid.',
  accountEmailTaken: (name, position) => `Email ini sudah dipakai ${name} (akun ${position}).`,
  accountEmailAlias: (name, position) =>
    `Mirip email ${name} (akun ${position}). Gmail menganggap titik dan +alias sebagai alamat yang sama.`,
  linkOpenedExternal: (host) => `Link ${host} dibuka di browser default.`,
  linkOpenFailed: (host) => `Gagal membuka link ${host} di browser.`,
  gridAddAccount: '+ Akun',
  gridAddProxy: '+ Proxy',
  gridAddVpn: '+ VPN',
  gridInfoLabel: 'Panduan, pengaturan, cadangan, tentang',
  gridAccountsAwake: 'Akun bangun',
  gridOf: (a,b)=>`${a} dari ${b}`,
  gridAllAwake: 'semua bangun, sesi tersimpan',
  gridSleepingNames: (n)=>`${n} tidur, sesi tersimpan`,
  gridNoAccountsYet: 'belum ada akun',
  gridProxyWebshare: 'Proxy Webshare',
  gridProxyLeft: (v)=>`Sisa ${v}`,
  gridProxyQuotaOf: (v)=>`dari kuota ${v}`,
  gridProxyNone: 'belum ada proxy Webshare',
  gridProxyUnread: 'sisa kuota belum terbaca',
  gridVpnNone: 'Belum ada',
  gridVpnOff: 'Belum terhubung',
  gridVpnOn: 'Terhubung',
  gridVpnConnecting: 'Menghubungkan…',
  gridVpnUsedBy: (n)=>`dipakai ${n}`,
  gridVpnAddHint: 'ketuk + VPN untuk menambah profil',
  gridYourAccounts: 'Akun kamu',
  gridAwake: '● Bangun',
  gridAsleep: '○ Tidur',
  gridRouteDirect: 'Jaringan langsung',
  gridRouteProxy: 'Proxy',
  gridLastExitIp: 'IP keluar terakhir',
  gridTodayProxy: (v)=>`Kuota proxy terpakai hari ini ${v}`,
  gridTodayVpn: (v)=>`Data lewat VPN hari ini ${v}`,
  gridTodayData: (v)=>`Data hari ini ${v}`,
  gridOpenChat: 'Buka chat',
  gridAccountMenu: (n)=>`Menu akun ${n}`,
  gridEmptyTitle: 'Belum ada akun',
  gridEmptyBody: 'Tambah akun pertama, pilih jalurnya (proxy, VPN, atau jaringan langsung), lalu login Muse di dalamnya.',
  gridBackToClaude: '‹ Kembali ke Muse',
  gridSwitchAccount: (n)=>`Pindah ke akun ${n}`,
  gridSpeedTest: 'Tes kecepatan',
  gridChangeRoute: 'Ganti jalur (proxy/VPN)',
  gridTzLanguage: 'Zona waktu & bahasa',
  gridChangeAvatar: 'Ganti avatar',
  gridRename: 'Ganti nama',
  gridTechDetail: 'Detail teknis',
  gridSleep: 'Tidurkan',
  gridWake: 'Bangunkan',
  gridDeleteAccount: 'Hapus akun',
  gridNavBack: 'Kembali (halaman)',
  gridNavForward: 'Maju (halaman)',
  gridNavReload: 'Muat ulang',
  gridNavHome: 'Halaman utama Muse',
  gridNavSite: 'Ganti situs muse.ai ⇄ meta.ai',
  gridSplitOn: 'Layar belah: nyalakan',
  gridSplitOff: 'Layar belah: matikan',
  gridNewTab: 'Tab baru akun ini',
  gridCloseTab: 'Tutup tab akun ini',
  gridOpenWindow: 'Buka di jendela sendiri',
  gridAddAccountTitle: 'Tambah akun',
  gridAddAccountBody: 'Akun baru dibuat dengan sesi sendiri yang terpisah dari akun lain. Jalurnya bisa dipilih setelah akun jadi.',
  gridAccountName: 'Nama akun',
  gridAccountNameHint: 'mis. gibran',
  gridAddProxyTitle: 'Tambah proxy Webshare',
  gridAddProxyBody: 'Tempel API key Webshare kamu. MuseRoom mengambil daftar proxy dan sisa kuotanya langsung, tidak perlu impor manual.',
  gridGroupName: 'Nama kelompok (boleh kosong)',
  gridApiKey: 'API key Webshare',
  gridApiKeyHint: 'tempel API key di sini',
  gridConnect: 'Hubungkan',
  gridConnecting: 'Menghubungkan…',
  gridProxyAdded: (n)=>`Proxy ${n} terhubung, sisa kuota terbaca di beranda`,
  gridAddVpnTitle: 'Tambah VPN',
  gridAddVpnBody: 'Tempel atau pilih file .conf WireGuard dari Proton VPN, sama seperti di Android. Satu profil bisa dipakai bergantian oleh akun yang kamu pilih lewat menu Ganti jalur.',
  gridProfileName: 'Nama profil',
  gridProfileNameHint: 'mis. VPN Jepang',
  gridCountry: 'Negara keluar (2 huruf, boleh kosong)',
  gridSaveVpn: 'Simpan VPN',
  gridSaving: 'Menyimpan…',
  gridVpnSaved: (n)=>`Profil ${n} tersimpan`,
  gridExistingProfiles: 'Profil tersimpan',
  gridDisconnect: 'Putuskan',
  gridDeleteProfile: 'Hapus profil',
  gridClickDetail: 'Klik untuk detail ›',
  gridProxyDetailTitle: 'Detail proxy Webshare',
  gridGroupLeft: 'Sisa',
  gridGroupUsed: 'Terpakai',
  gridGroupQuota: 'Kuota',
  gridGroupReset: 'Reset / akhir periode',
  gridGroupProxies: (n)=>`${n} proxy`,
  gridRefresh: 'Segarkan',
  gridEdit: 'Edit',
  gridDeleteGroup: 'Hapus kelompok',
  gridRekey: 'Ganti API key',
  gridNewApiKey: 'API key baru',
  gridNoGroups: 'Belum ada kelompok proxy. Tambah lewat + Proxy.',
  gridWgConf: 'Isi file .conf WireGuard (mis. dari Proton VPN)',
  gridWgConfHint: 'tempel isi file .conf di sini, atau pilih filenya',
  gridWgConfKeep: 'kosongkan untuk mempertahankan .conf tersimpan, atau tempel/pilih .conf baru',
  gridWgPickFile: 'Pilih file .conf…',
  gridCancelEdit: 'Batal edit',
  gridRenameTitle: 'Ganti nama akun',
  gridSave: 'Simpan',
  gridTzTitle: 'Zona waktu & bahasa',
  gridTzBody: 'Kosongkan untuk mengikuti negara jalur akun ini.',
  gridAvatarTitle: 'Ganti avatar',
  gridAvatarColor: 'Warna avatar',
  gridAvatarPhotoPick: 'Pilih foto…',
  gridAvatarPhotoRemove: 'Hapus foto',
  gridDetailTitle: 'Detail teknis',
  gridDetailRoute: 'Jalur',
  gridDetailLogin: 'Status login',
  gridDetailLoggedIn: 'Sudah login',
  gridDetailLoggedOut: 'Belum login',
  gridDetailEmail: 'Email',
  gridDetailTimezone: 'Zona waktu',
  gridDetailLocale: 'Bahasa halaman',
  gridDetailLastOpened: 'Terakhir dibuka',
  gridDetailUsage: 'Kuota Muse',
  gridAuto: 'Otomatis',
  gridSpeedTitle: 'Tes kecepatan',
  gridSpeedRunning: 'Menguji jalur…',
  gridSpeedLatency: (ms)=>`Latensi proxy ${ms} ms`,
  gridSpeedNoLatency: 'Jalur menjawab, latensi tidak terbaca.',
  gridSpeedFailed: 'Jalur tidak menjawab.',
  gridAboutBody: 'Satu tempat buat banyak akun Muse, masing-masing dengan jalurnya sendiri (proxy atau VPN).',
  gridVersion: (v)=>`MuseRoom versi ${v}`
}

const en: Dict = {
  addAccount: 'Add account',
  neverProbed: 'Never probed',
  connection: 'Pick the account route',
  reconnectTitle: 'Reconnect account',
  popupProxy: 'Proxy',
  popupDirect: 'No proxy (direct)',
  popupPickHint: 'Pick a proxy, then lock it if this account must keep that IP.',
  popupPoolEmpty: 'No proxies yet.\nAdd one with + Proxy on the home screen.',
  popupLock: 'Lock IP',
  popupLockHint: 'Proxy locked to this account; not offered to other accounts.',
  popupCountry: 'Country',
  popupHeld: 'This proxy is used by another account.',
  lockLimit: 'A proxy is already locked in this session. Unlock it first to lock another one.',
  colLock: 'Lock',
  changeIp: 'Change route (proxy/VPN)',
  changeIpNow: 'Now',
  reopenPopup: 'Open the connection popup again',
  changeIpFailed: 'The new proxy could not be used. The account stays on its old proxy.',
  changeIpMissing: 'That proxy is no longer in the pool.',
  chipDirect: 'Direct',
  changeVpsNone: 'No VPN (proxy pool / direct)',
  changeVpsWins: 'This account exits through the VPN while its profile is connected; otherwise it uses its proxy / direct network.',
  vpsRouteLabel: 'VPN route',
  nextWithoutProxyVps: 'Next without proxy/VPN',
  connect: 'Connect',
  connectBusy: 'Connecting...',
  changeIpConnectingVps: (name) => `Connecting VPN ${name}...`,
  changeIpApplying: 'Applying new IP and checking the connection...',
  popupProxyOffHint: 'Proxy toggle is off: this account does not use a pool proxy.',
  routeCheckTitle: 'Connection check before opening Muse',
  routeCheckSub: 'Confirm the exit IP, location and timezone for this account:',
  routeCheckChecking: 'Checking exit IP, location and timezone through the account\'s route...',
  routeCheckIp: 'Exit IP',
  routeCheckLocation: 'Location',
  routeCheckTimezone: 'Timezone',
  routeCheckRoute: 'Route',
  routeCheckRouteVps: 'VPN',
  routeCheckRouteProxy: 'Proxy pool',
  routeCheckRouteDirect: 'Direct',
  routeCheckPcClock: 'This PC clock (no route country yet)',
  routeCheckRetry: 'Check again',
  routeCheckOpen: 'Open Muse',
  routeCheckError: 'Could not read the exit IP through this route. Try again or change the route.',
  routeCheckFailed: 'Route check failed',
  routeCheckTimezoneHint: 'Timezone used by this account\'s Muse pages.',
  changeVpsEmpty: 'No VPN profile yet. Add one with + VPN on the home screen.',
  changeVpsPick: 'Pick a VPN profile first to connect.',
  changeVpsLock: 'Lock VPN to this account',
  changeVpsLockHint: 'When locked, no other account can use this VPN.',
  changeVpsHeld: 'This VPN is locked to another account.',
  changeVpsStatusFree: 'Free for any account',
  changeVpsStatusUsed: 'Used by another account (still shareable)',
  changeVpsStatusLocked: 'Locked to this account',
  changeVpsSharedLockBlocked: 'This VPN is used by other accounts. Release it first to lock.',
  loggedIn: 'Connected',
  removeAccount: 'Delete account',
  removeTitle: (label) => `Delete account "${label}"?`,
  removeMessage: 'All login data for this account will be permanently deleted.',
  removeConfirm: 'Delete',
  removeFailed: 'Failed to delete the account.',
  cancel: 'Cancel',
  settingsTitle: 'Settings',
  theme: 'Theme',
  themeDark: 'Dark',
  themeLight: 'Light',
  themeSystem: 'System',
  language: 'Language',
  languageId: 'Indonesian',
  languageEn: 'English',
  notifications: 'Notifications',
  notificationsHint: 'Shown when the app is minimized / in the tray',
  autostart: 'Start automatically with Windows',
  autostartHint: 'MuseRoom opens on its own when you sign in to Windows.',
  close: 'Close',
  about: 'About',
  backupTitle: 'Backup',
  backupUndo: 'Undo last restore',
  backupPassword: 'Backup password',
  backupPasswordConfirm: 'Repeat backup password',
  backupPasswordRestore: 'Backup file password',
  backupPickedFile: (name) => `Selected file: ${name}`,
  backupPickAnother: 'Pick another file',
  backupPasswordPlaceholder: 'At least 8 characters',
  backupPasswordHint: 'This password is not stored anywhere. Without the same password the backup file cannot be opened.',
  backupPasswordShort: 'Password must be at least 8 characters.',
  backupPasswordMismatch: 'Password confirmation does not match.',
  backupUndone: 'Last restore was undone.',
  backupCanceled: 'Canceled.',
  backupConfirmTitle: 'Backup confirmation',
  backupConfirmUndo: 'Restore data to the state before the last restore?',
  backupNoteUndo: 'Only available after a restore; the undo copy is kept once.',
  mrbakDesc: 'One backup for phone and PC (.mrbak): export here, import in MuseRoom Android, and vice versa. Login sessions are not included; sign in once per account after importing.',
  mrbakExport: 'Export .mrbak (phone/PC)',
  mrbakImport: 'Import .mrbak (phone/PC)',
  mrbakExportTitle: 'Export .mrbak backup',
  mrbakImportTitle: 'Import .mrbak backup',
  mrbakConfirmExport: 'Create a password-encrypted .mrbak file? The same file opens on phone and PC.',
  mrbakConfirmImport: 'Import this backup? Merge skips accounts with the same name; an undo copy is saved automatically.',
  mrbakReplace: 'Replace all data',
  mrbakReplaceHint: 'Off = merge with current data. On = current data is replaced by the backup.',
  mrbakExported: (accounts, proxies, path) => `.mrbak backup saved (${accounts} accounts, ${proxies} proxies): ${path}`,
  mrbakImported: (accounts, proxies) => `.mrbak backup imported: ${accounts} new accounts, ${proxies} new proxies. Sign in once per account.`,
  guideTitle: 'Guide',
  updateCheck: 'Check for updates',
  updateChecking: 'Checking…',
  updateLatest: (version) => `Already on the latest version (v${version}).`,
  updateAvailableText: (version) => `Update available: v${version}. Download the installer and install over this one; data is kept.`,
  updateNone: 'No update release has been published yet.',
  updateOpen: 'Open download page',
  reload: 'Reload',
  toggleSite: 'Switch muse.ai / meta.ai',
  closePanel: 'Close panel',
  loading: 'Loading…',
  closeTab: 'Close tab',
  updateAvailable: (v) => `Update ${v} available…`,
  vpsRequiredBanner: (name) => `VPN required mode is on. VPN profile: ${name}.`,
  vpsConnectNow: 'Connect VPN',
  vpsConnecting: 'Connecting VPN…',
  vpsFailed: 'The VPN tunnel could not connect.',
  vpsNoProfile: 'No VPN profile is selected yet.',
  vpsOnline: 'Connected',
  vpsOff: 'Inactive',
  vpsActiveBanner: 'Tunnel is active —',
  vpsAutoConnect: 'Auto-connect & stay active in the background',
  vpsAutoConnectHint: 'Keep the tunnel alive when the window is closed to the tray.',
  vpsError: 'Failed',
  tzLabel: 'Timezone (world time)',
  tzAuto: 'Automatic (follow proxy/VPN country)',
  tzPcClock: 'This PC clock',
  tzHint: 'Used by this account\'s Muse pages when they read the clock and date; follows the proxy/VPN country automatically unless picked manually.',
  tzAutoShort: 'auto',
  localeAuto: 'Automatic (follow route country)',
  tzSourceVps: 'Automatic from VPN',
  tzSourceProxy: 'Automatic from proxy',
  tzSourcePc: 'Automatic: no VPN/proxy country yet - follows the PC clock',
  tzSourceCurrent: 'Automatic from the account\'s current route',
  tzSourceNoCountry: 'VPN country not detected yet',
  accountEmail: 'Account email',
  accountEmailPlaceholder: 'name@example.com',
  accountEmailHint: 'Used to detect duplicate emails and autofill the Muse login page.',
  accountEmailInvalid: 'Invalid email format.',
  accountEmailTaken: (name, position) => `This email is already used by ${name} (account ${position}).`,
  accountEmailAlias: (name, position) =>
    `Similar to ${name}'s email (account ${position}). Gmail treats dots and +aliases as the same address.`,
  linkOpenedExternal: (host) => `Link ${host} opened in your default browser.`,
  linkOpenFailed: (host) => `Failed to open link ${host} in the browser.`,
  gridAddAccount: '+ Account',
  gridAddProxy: '+ Proxy',
  gridAddVpn: '+ VPN',
  gridInfoLabel: 'Guide, settings, backup, about',
  gridAccountsAwake: 'Accounts awake',
  gridOf: (a,b)=>`${a} of ${b}`,
  gridAllAwake: 'all awake, sessions saved',
  gridSleepingNames: (n)=>`${n} asleep, sessions saved`,
  gridNoAccountsYet: 'no accounts yet',
  gridProxyWebshare: 'Webshare proxy',
  gridProxyLeft: (v)=>`${v} left`,
  gridProxyQuotaOf: (v)=>`of ${v} quota`,
  gridProxyNone: 'no Webshare proxy yet',
  gridProxyUnread: 'quota left not readable yet',
  gridVpnNone: 'None yet',
  gridVpnOff: 'Not connected',
  gridVpnOn: 'Connected',
  gridVpnConnecting: 'Connecting…',
  gridVpnUsedBy: (n)=>`used by ${n}`,
  gridVpnAddHint: 'use + VPN to add a profile',
  gridYourAccounts: 'Your accounts',
  gridAwake: '● Awake',
  gridAsleep: '○ Asleep',
  gridRouteDirect: 'Direct network',
  gridRouteProxy: 'Proxy',
  gridLastExitIp: 'Last exit IP',
  gridTodayProxy: (v)=>`Proxy quota used today ${v}`,
  gridTodayVpn: (v)=>`Data via VPN today ${v}`,
  gridTodayData: (v)=>`Data today ${v}`,
  gridOpenChat: 'Open chat',
  gridAccountMenu: (n)=>`Account menu ${n}`,
  gridEmptyTitle: 'No accounts yet',
  gridEmptyBody: 'Add your first account, pick its route (proxy, VPN, or direct network), then sign in to Muse inside it.',
  gridBackToClaude: '‹ Back to Muse',
  gridSwitchAccount: (n)=>`Switch to account ${n}`,
  gridSpeedTest: 'Speed test',
  gridChangeRoute: 'Change route (proxy/VPN)',
  gridTzLanguage: 'Timezone & language',
  gridChangeAvatar: 'Change avatar',
  gridRename: 'Rename',
  gridTechDetail: 'Technical detail',
  gridSleep: 'Put to sleep',
  gridWake: 'Wake up',
  gridDeleteAccount: 'Delete account',
  gridNavBack: 'Back (page)',
  gridNavForward: 'Forward (page)',
  gridNavReload: 'Reload',
  gridNavHome: 'Muse home page',
  gridNavSite: 'Switch site muse.ai ⇄ meta.ai',
  gridSplitOn: 'Split view: turn on',
  gridSplitOff: 'Split view: turn off',
  gridNewTab: 'New tab for this account',
  gridCloseTab: 'Close this account tab',
  gridOpenWindow: 'Open in its own window',
  gridAddAccountTitle: 'Add account',
  gridAddAccountBody: 'A new account gets its own session, separate from other accounts. Its route can be picked next.',
  gridAccountName: 'Account name',
  gridAccountNameHint: 'e.g. gibran',
  gridAddProxyTitle: 'Add Webshare proxy',
  gridAddProxyBody: 'Paste your Webshare API key. MuseRoom fetches the proxy list and quota left directly, no manual import.',
  gridGroupName: 'Group name (optional)',
  gridApiKey: 'Webshare API key',
  gridApiKeyHint: 'paste the API key here',
  gridConnect: 'Connect',
  gridConnecting: 'Connecting…',
  gridProxyAdded: (n)=>`Proxy ${n} connected, quota left shows on the home screen`,
  gridAddVpnTitle: 'Add VPN',
  gridAddVpnBody: 'Paste or choose a WireGuard .conf file from Proton VPN, just like Android. One profile can be shared by accounts you pick via Change route.',
  gridProfileName: 'Profile name',
  gridProfileNameHint: 'e.g. Japan VPN',
  gridCountry: 'Exit country (2 letters, optional)',
  gridSaveVpn: 'Save VPN',
  gridSaving: 'Saving…',
  gridVpnSaved: (n)=>`Profile ${n} saved`,
  gridExistingProfiles: 'Saved profiles',
  gridDisconnect: 'Disconnect',
  gridDeleteProfile: 'Delete profile',
  gridClickDetail: 'Click for detail ›',
  gridProxyDetailTitle: 'Webshare proxy detail',
  gridGroupLeft: 'Left',
  gridGroupUsed: 'Used',
  gridGroupQuota: 'Quota',
  gridGroupReset: 'Reset / period end',
  gridGroupProxies: (n)=>`${n} proxies`,
  gridRefresh: 'Refresh',
  gridEdit: 'Edit',
  gridDeleteGroup: 'Delete group',
  gridRekey: 'Replace API key',
  gridNewApiKey: 'New API key',
  gridNoGroups: 'No proxy groups yet. Add one via + Proxy.',
  gridWgConf: 'WireGuard .conf file contents (e.g. from Proton VPN)',
  gridWgConfHint: 'paste the .conf contents here, or pick the file',
  gridWgConfKeep: 'leave empty to keep the stored .conf, or paste/pick a new one',
  gridWgPickFile: 'Pick a .conf file…',
  gridCancelEdit: 'Cancel edit',
  gridRenameTitle: 'Rename account',
  gridSave: 'Save',
  gridTzTitle: 'Timezone & language',
  gridTzBody: 'Leave empty to follow this account route country.',
  gridAvatarTitle: 'Change avatar',
  gridAvatarColor: 'Avatar colour',
  gridAvatarPhotoPick: 'Pick a photo…',
  gridAvatarPhotoRemove: 'Remove photo',
  gridDetailTitle: 'Technical detail',
  gridDetailRoute: 'Route',
  gridDetailLogin: 'Login status',
  gridDetailLoggedIn: 'Signed in',
  gridDetailLoggedOut: 'Not signed in',
  gridDetailEmail: 'Email',
  gridDetailTimezone: 'Timezone',
  gridDetailLocale: 'Page language',
  gridDetailLastOpened: 'Last opened',
  gridDetailUsage: 'Muse quota',
  gridAuto: 'Automatic',
  gridSpeedTitle: 'Speed test',
  gridSpeedRunning: 'Testing the route…',
  gridSpeedLatency: (ms)=>`Proxy latency ${ms} ms`,
  gridSpeedNoLatency: 'The route answered, latency was not readable.',
  gridSpeedFailed: 'The route did not answer.',
  gridAboutBody: 'One place for many Muse accounts, each with its own route (proxy or VPN).',
  gridVersion: (v)=>`MuseRoom version ${v}`
}


export const DICTS: Record<Language, Dict> = { id, en }

export function getDict(lang: Language): Dict {
  return DICTS[lang] ?? id
}
